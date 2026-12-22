#!/usr/bin/env python3
"""Cause real TCP failures and check that `sennet why` explains them.

    sudo python3 tests/failure_lab.py path/to/sennet

Each scenario gets its own client, router and server network namespaces. One
recorder watches the kernel; its output is then split per namespace, so every
verdict is checked three ways: with both servers' recordings, with only the
client's, and as a single recording of one host that ran both ends.

A one-sided verdict may be less specific, but it must never be wrong.
"""

import json
import os
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

LINGER_RESET = struct.pack("ii", 1, 0)
PORT = 8080
UNKNOWN = ("unknown", "unproven")


def sh(*command, **kwargs):
    subprocess.run(command, check=True, **kwargs)


class Net:
    """client 10.N.1.2 -- router -- 10.N.2.2 server"""

    def __init__(self, number, name):
        self.n, self.name = number, name
        self.c, self.r, self.s = (f"lab{number}{x}" for x in "crs")
        self.server_ip, self.server_ip6 = f"10.{number}.2.2", f"fd00:{number}:2::2"

    def up(self):
        for ns in (self.c, self.r, self.s):
            sh("ip", "netns", "add", ns)
            sh("ip", "-n", ns, "link", "set", "lo", "up")
        for ns, side in ((self.c, 1), (self.s, 2)):
            # From inside ns: older kernels first create eth0 in the caller's namespace, which may have one.
            sh("ip", "-n", ns, "link", "add", "eth0", "type", "veth", "peer", "name", f"p{side}", "netns", self.r)
            for where, dev, host in ((ns, "eth0", 2), (self.r, f"p{side}", 1)):
                sh("ip", "-n", where, "addr", "add", f"10.{self.n}.{side}.{host}/24", "dev", dev)
                sh("ip", "-n", where, "addr", "add", f"fd00:{self.n}:{side}::{host}/64", "dev", dev, "nodad")
                sh("ip", "-n", where, "link", "set", dev, "up")
            sh("ip", "-n", ns, "route", "add", "default", "via", f"10.{self.n}.{side}.1")
            sh("ip", "-n", ns, "route", "add", "default", "via", f"fd00:{self.n}:{side}::1")
        self.sysctl(self.r, "net.ipv4.ip_forward", 1)
        self.sysctl(self.r, "net.ipv6.conf.all.forwarding", 1)
        # Give up quickly, so that timeouts take seconds instead of minutes.
        self.sysctl(self.c, "net.ipv4.tcp_syn_retries", 1)
        self.sysctl(self.c, "net.ipv4.tcp_retries2", 4)

    def down(self):
        for ns in (self.c, self.r, self.s):
            subprocess.run(["ip", "netns", "del", ns], stderr=subprocess.DEVNULL)

    def sysctl(self, ns, key, value):
        sh("ip", "netns", "exec", ns, "sysctl", "-qw", f"{key}={value}")

    def nft(self, ns, hook, rules, kind="filter", priority=0):
        body = "\n".join(rules)
        text = f"table inet t_{hook} {{\nchain c {{\ntype {kind} hook {hook} priority {priority};\n{body}\n}}\n}}\n"
        sh("ip", "netns", "exec", ns, "nft", "-f", "-", input=text.encode())

    def inode(self, ns):
        return os.stat(f"/run/netns/{ns}").st_ino

    def open_socket(self, ns, family=socket.AF_INET):
        """A socket belongs to the namespace of the thread that creates it."""
        out = []

        def make():
            with open(f"/run/netns/{ns}") as f:
                os.setns(f.fileno(), os.CLONE_NEWNET)
            out.append(socket.socket(family, socket.SOCK_STREAM))

        t = threading.Thread(target=make)
        t.start()
        t.join()
        return out[0]

    def listen(self, backlog=16, family=socket.AF_INET):
        s = self.open_socket(self.s, family)
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("::" if family == socket.AF_INET6 else "0.0.0.0", PORT))
        s.listen(backlog)
        return s

    def connect(self, family=socket.AF_INET, host=None):
        c = self.open_socket(self.c, family)
        c.settimeout(25)
        c.connect((host or (self.server_ip6 if family == socket.AF_INET6 else self.server_ip), PORT))
        return c

    def pair(self, family=socket.AF_INET):
        listener = self.listen(family=family)
        client = self.connect(family)
        server, _ = listener.accept()
        server.settimeout(25)
        client.sendall(b"ping")
        server.recv(16)
        server.sendall(b"pong")
        client.recv(16)
        return client, server, listener


def expect_error(action):
    try:
        action()
    except OSError:
        return
    raise AssertionError("the connection did not fail")


def exchange(client, payload=b"x"):
    client.sendall(payload)
    if not client.recv(16):
        raise ConnectionError("closed")


def reset_close(s):
    s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, LINGER_RESET)
    s.close()


# --- scenarios -------------------------------------------------------------


def client_resets(net):
    client, server, _ = net.pair()
    reset_close(client)
    expect_error(lambda: server.recv(16) or server.recv(16))


def server_resets(net, family=socket.AF_INET):
    client, server, _ = net.pair(family)
    reset_close(server)
    expect_error(lambda: client.recv(16))


def server_resets_ipv6(net):
    server_resets(net, socket.AF_INET6)


def server_resets_behind_nat(net):
    net.nft(net.r, "postrouting", ['oifname "p2" masquerade'], "nat", 100)
    server_resets(net)


def server_killed(net):
    # A real separate process: forking here would copy other scenarios' sockets.
    code = f"import socket, time; s = socket.create_server(('', {PORT})); print(flush=True); c = s.accept(); time.sleep(60)"
    server = subprocess.Popen(
        ["ip", "netns", "exec", net.s, sys.executable, "-c", code], stdout=subprocess.PIPE
    )
    server.stdout.readline()
    client = net.connect()
    client.sendall(b"never read")
    time.sleep(0.5)
    server.kill()
    server.wait()
    expect_error(lambda: client.recv(16))


def nothing_listening(net):
    expect_error(net.connect)


def server_firewall_drops(net):
    net.nft(net.s, "input", [f"tcp dport {PORT} drop"])
    listener = net.listen()
    expect_error(net.connect)
    listener.close()


def server_firewall_rejects(net):
    net.nft(net.s, "input", [f"tcp dport {PORT} reject with tcp reset"])
    listener = net.listen()
    expect_error(net.connect)
    listener.close()


def client_firewall_drops(net):
    net.nft(net.c, "output", [f"tcp dport {PORT} drop"])
    listener = net.listen()
    expect_error(net.connect)
    listener.close()


def accept_queue_full(net):
    listener = net.listen(backlog=0)
    first = net.connect()  # fills the queue; nobody calls accept()
    expect_error(net.connect)
    first.close()
    listener.close()


def idle_nat(net, verdict):
    net.sysctl(net.r, "net.netfilter.nf_conntrack_tcp_loose", 0)
    net.nft(net.r, "forward", [f"ct state invalid {verdict}"])
    net.nft(net.r, "postrouting", ['oifname "p2" masquerade'], "nat", 100)
    net.sysctl(net.r, "net.netfilter.nf_conntrack_tcp_timeout_established", 3)
    client, server, _ = net.pair()
    time.sleep(6)
    expect_error(lambda: exchange(client))
    return client, server


def idle_nat_resets(net):
    return idle_nat(net, "reject with tcp reset")


def idle_nat_drops(net):
    return idle_nat(net, "drop")


def path_resets(net):
    client, server, _ = net.pair()
    net.nft(net.r, "forward", [f"tcp dport {PORT} reject with tcp reset"])
    expect_error(lambda: exchange(client))
    return client, server


def path_goes_dark(net):
    client, server, _ = net.pair()
    net.nft(net.r, "forward", ["drop"])
    expect_error(lambda: exchange(client))
    return client, server


def large_packets_lost(net):
    net.nft(net.r, "forward", ["meta length > 1300 drop"])
    client, server, _ = net.pair()
    expect_error(lambda: exchange(client, b"x" * 20000))
    return client, server


def closed_connection_reused(net):
    client, server, _ = net.pair()
    server.close()
    time.sleep(0.3)
    client.sendall(b"too late")
    time.sleep(0.3)
    expect_error(lambda: client.sendall(b"again") or client.recv(16) or client.sendall(b"x"))


def no_such_host(net):
    net.sysctl(net.c, "net.ipv4.tcp_syn_retries", 4)
    expect_error(lambda: net.connect(host=f"10.{net.n}.2.99"))


def healthy(net):
    client, server, _ = net.pair()
    exchange_ok = threading.Thread(target=lambda: server.sendall(server.recv(1 << 20)[:8]))
    exchange_ok.start()
    client.sendall(b"y" * 1000)
    client.recv(16)
    exchange_ok.join()
    client.close()
    server.recv(16)
    server.close()


def healthy_open(net):
    client, server, _ = net.pair()
    return client, server


IDLE = ("idle_timeout_on_path", "likely")
# scenario, verdict from both ends, verdict from the client alone
SCENARIOS = [
    (client_resets, ("local_reset", "proven"), ("local_reset", "proven")),
    (server_resets, ("remote_reset", "proven"), UNKNOWN),
    (server_resets_ipv6, ("remote_reset", "proven"), UNKNOWN),
    (server_resets_behind_nat, ("remote_reset", "proven"), UNKNOWN),
    (server_killed, ("remote_process_exited", "proven"), UNKNOWN),
    (nothing_listening, ("connection_refused", "proven"), ("connection_refused", "likely")),
    (server_firewall_drops, ("remote_firewall", "proven"), UNKNOWN),
    (server_firewall_rejects, ("remote_firewall", "proven"), ("connection_refused", "likely")),
    (client_firewall_drops, ("local_firewall", "proven"), ("local_firewall", "proven")),
    (accept_queue_full, ("accept_queue_full", "proven"), UNKNOWN),
    (idle_nat_resets, IDLE, IDLE),
    (idle_nat_drops, IDLE, IDLE),
    (path_resets, ("reset_on_path", "proven"), UNKNOWN),
    (path_goes_dark, UNKNOWN, UNKNOWN),
    (large_packets_lost, ("packet_too_large_for_path", "likely"), ("packet_too_large_for_path", "likely")),
    (closed_connection_reused, ("closed_connection_reused", "proven"), ("closed_connection_reused", "proven")),
    (no_such_host, ("destination_unreachable", "proven"), ("destination_unreachable", "proven")),
    (healthy, None, None),
    (healthy_open, None, None),
]


def why(sennet, *args, idle):
    extra = ["--idle-timeout", "3"] if idle else []
    out = subprocess.run([sennet, "why", "--json", *args, *extra], check=True, capture_output=True)
    found = {(v["cause"], v["confidence"]) for v in json.loads(out.stdout)}
    return found


def main():
    sennet = os.path.abspath(sys.argv[1])
    only = set(sys.argv[2:])
    chosen = [s for s in SCENARIOS if not only or s[0].__name__ in only]
    nets = [Net(i + 1, s[0].__name__) for i, s in enumerate(chosen)]
    for net in nets:
        net.down()
    folder = tempfile.mkdtemp(prefix="sennet-lab-")
    recording = os.path.join(folder, "all.jsonl")
    print(f"kernel {os.uname().release}, {len(chosen)} scenarios, output in {folder}")
    recorder = None
    failures = 0
    try:
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(Net.up, nets))
        recorder = subprocess.Popen([sennet, "record", "-o", recording], stderr=subprocess.PIPE, text=True)
        while "Recording to" not in (line := recorder.stderr.readline()):
            if not line:
                sys.exit("the recorder did not start")
            print(line.strip())

        # People ask while the recorder is still running, seconds after a failure.
        with socket.socket() as s:
            s.connect_ex(("127.0.0.1", 9))
        time.sleep(1)
        live = subprocess.run([sennet, "why", recording, "--port", "9", "--json"], stdout=subprocess.PIPE)
        if live.returncode or not json.loads(live.stdout):
            sys.exit("FAIL a failure was not visible 1s later, while still recording")

        held, errors = [], {}

        def play(net, scenario):
            try:
                held.append(scenario(net))
            except Exception as e:  # reported below, with the other results
                errors[net.name] = repr(e)

        threads = [threading.Thread(target=play, args=(n, s[0])) for n, s in zip(nets, chosen)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        time.sleep(3)  # servers are only ruled out by what happened after the failure
        recorder.send_signal(signal.SIGINT)
        print(recorder.stderr.read().strip())
        if recorder.wait(10):
            sys.exit("the recorder failed")

        lines = [json.loads(line) for line in open(recording)]
        lost = max(x["lost"] for x in lines if x["type"] == "checkpoint")
        print(f"{sum(x['type'] == 'connection' for x in lines)} connections, {lost} observations lost\n")

        def split(net, ns, label):
            inode = net.inode(ns)
            path = os.path.join(folder, f"{net.name}.{label}.jsonl")
            with open(path, "w") as f:
                for x in lines:
                    if x["type"] in ("header", "checkpoint") or x["netns"] == inode:
                        f.write(json.dumps({**x, "host": label} if x["type"] == "header" else x) + "\n")
            return path

        for net, (scenario, both, alone) in zip(nets, chosen):
            client, server = split(net, net.c, "client"), split(net, net.s, "server")
            merged = os.path.join(folder, f"{net.name}.merged.jsonl")
            with open(merged, "w") as f:
                inodes = {net.inode(net.c), net.inode(net.s)}
                f.writelines(json.dumps(x) + "\n" for x in lines if x.get("netns") in inodes or "netns" not in x)
            idle = scenario in (idle_nat_resets, idle_nat_drops)
            got = [
                why(sennet, client, "--peer", server, idle=idle),
                why(sennet, client, idle=idle),
                why(sennet, merged, idle=idle),
            ]
            # One host sees its own firewall, and tells the story from the receiving end.
            renamed = {"remote_firewall": "local_firewall", "local_reset": "remote_reset"}
            on_one_host = {(renamed.get(both[0], both[0]), both[1])} if both else set()
            want = [{both} if both else set(), {alone} if alone else set(), on_one_host]
            error = errors.get(net.name)
            ok = got == want and not error
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'} {net.name:28} {' / '.join(both) if both else 'no verdict'}")
            if not ok:
                for label, g, w in zip(("both ends", "client only", "one host"), got, want):
                    if g != w:
                        print(f"       {label}: got {sorted(g)}, want {sorted(w)}")
                if error:
                    print(f"       scenario: {error}")
    finally:
        if recorder and recorder.poll() is None:
            recorder.kill()
        for net in nets:
            net.down()
    print(f"\n{len(chosen) - failures}/{len(chosen)} scenarios explained correctly")
    sys.exit(bool(failures))


if __name__ == "__main__":
    main()
