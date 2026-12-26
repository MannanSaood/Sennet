#!/usr/bin/env python3
"""Run the failure lab and save what the tools really print, for the website.

    sudo python3 tests/capture_lab_output.py path/to/sennet output-folder

Everything under web/src/content/lab comes from here; nothing there is typed by
hand. It takes about seven minutes, because two scenarios wait out the full AWS
(350s) and Azure (240s) idle timeouts instead of the lab's shortened ones.
"""

import functools
import glob
import os
import subprocess
import sys
import tempfile
import threading
import time

import failure_lab as lab

OUT = os.path.abspath(sys.argv[2])
RESETS = "tcp[tcpflags] & tcp-rst != 0"
EVERYTHING = f"tcp port {lab.PORT}"


def save(name, text):
    with open(os.path.join(OUT, name + ".txt"), "w") as f:
        f.write(text.strip("\n") + "\n")


def run(ns, *command):
    done = subprocess.run(
        ["ip", "netns", "exec", ns, *command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
    )
    return done.stdout


class Tcpdump:
    def __init__(self, ns, name, expression):
        self.name = name
        self.process = subprocess.Popen(
            ["ip", "netns", "exec", ns, "tcpdump", "-nn", "-l", "--immediate-mode", "-i", "any", expression],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        while "listening on" not in (line := self.process.stderr.readline()):
            if not line:
                raise RuntimeError("tcpdump did not start")

    def stop(self):
        time.sleep(1)
        self.process.terminate()
        save(self.name, self.process.communicate()[0])


def watched(scenario, expression):
    """The same scenario, with tcpdump running on both servers."""

    @functools.wraps(scenario)
    def play(net):
        name = scenario.__name__
        dumps = [Tcpdump(net.c, f"{name}.tcpdump-client", expression), Tcpdump(net.s, f"{name}.tcpdump-server", expression)]
        try:
            return scenario(net)
        finally:
            for d in dumps:
                d.stop()

    return play


def accept_queue_full(net):
    def look():
        time.sleep(1.5)  # the second connection is still waiting
        save("accept_queue_full.ss", run(net.s, "ss", "-ltn"))

    looking = threading.Thread(target=look)
    looking.start()
    lab.accept_queue_full(net)
    looking.join()
    save("accept_queue_full.nstat", run(net.s, "nstat", "-az", "TcpExtListenOverflows", "TcpExtListenDrops"))


def large_packets_lost(net):
    def look():
        time.sleep(2)
        save("large_packets_lost.ss", run(net.c, "ss", "-tin", "dport", f"= :{lab.PORT}"))

    looking = threading.Thread(target=look)
    looking.start()
    held = lab.large_packets_lost(net)
    looking.join()
    for size in (1200, 1472):
        save(f"large_packets_lost.ping-{size}", run(net.c, "ping", "-M", "do", "-c", "2", "-W", "1", "-s", str(size), net.server_ip))
    return held


def nothing_listening(net):
    lab.nothing_listening(net)
    save("nothing_listening.ss", run(net.s, "ss", "-ltn"))


def idle(net, seconds, verdict):
    """lab.idle_nat, waiting as long as the real device would."""
    net.sysctl(net.r, "net.netfilter.nf_conntrack_tcp_loose", 0)
    net.nft(net.r, "forward", [f"ct state invalid {verdict}"])
    net.nft(net.r, "postrouting", ['oifname "p2" masquerade'], "nat", 100)
    net.sysctl(net.r, "net.netfilter.nf_conntrack_tcp_timeout_established", seconds)
    client, server, _ = net.pair()
    time.sleep(5)
    save(f"idle_{seconds}s.ss", run(net.c, "ss", "-tno", "state", "established"))
    time.sleep(seconds - 3)
    lab.expect_error(lambda: lab.exchange(client))
    return client, server


def idle_350s(net):
    return idle(net, 350, "reject with tcp reset")


def idle_240s(net):
    return idle(net, 240, "drop")


REPLACED = {
    "server_resets": watched(lab.server_resets, RESETS),
    "path_resets": watched(lab.path_resets, RESETS),
    "nothing_listening": watched(nothing_listening, EVERYTHING),
    "server_firewall_drops": watched(lab.server_firewall_drops, EVERYTHING),
    "server_firewall_rejects": watched(lab.server_firewall_rejects, EVERYTHING),
    "closed_connection_reused": watched(lab.closed_connection_reused, EVERYTHING),
    "accept_queue_full": accept_queue_full,
    "large_packets_lost": large_packets_lost,
}


def main():
    sennet = os.path.abspath(sys.argv[1])
    os.makedirs(OUT, exist_ok=True)
    tempfile.tempdir = tempfile.mkdtemp()
    lab.SCENARIOS = [(REPLACED.get(s.__name__, s), both, alone) for s, both, alone in lab.SCENARIOS]
    lab.SCENARIOS += [(idle_350s, lab.IDLE, lab.IDLE), (idle_240s, lab.IDLE, lab.IDLE)]
    sys.argv = [sys.argv[0], sennet]
    try:
        lab.main()
    except SystemExit as result:
        if result.code:
            raise

    folder, = glob.glob(os.path.join(tempfile.tempdir, "sennet-lab-*"))
    os.chdir(folder)
    for scenario, both, _ in lab.SCENARIOS:
        name = scenario.__name__
        if not both:
            continue
        # The lab's shortened idle timeout has to be named; the real ones do not.
        extra = ["--idle-timeout", "3"] if name.startswith("idle_nat") else []
        for label, command in (
            ("both", [f"{name}.client.jsonl", "--peer", f"{name}.server.jsonl"]),
            ("client", [f"{name}.client.jsonl"]),
        ):
            out = subprocess.run([sennet, "why", *command, *extra], check=True, stdout=subprocess.PIPE, text=True)
            save(f"{name}.{label}", out.stdout)
    version = subprocess.run([sennet, "--version"], stdout=subprocess.PIPE, text=True).stdout.strip()
    save("about", f"{version}, Linux {os.uname().release}, {time.strftime('%Y-%m-%d', time.gmtime())}")


if __name__ == "__main__":
    main()
