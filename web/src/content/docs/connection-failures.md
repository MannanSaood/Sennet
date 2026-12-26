# Find out who killed your connection

`connection reset by peer` and `connection timed out` say what happened, not who did it. Sennet
records how TCP connections end, inside the Linux kernel, and tells you the cause, the evidence and
what to do next. When the evidence is not there, it says so instead of guessing.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
```

Recording needs Linux 5.8 or newer with BTF, on x86-64 or ARM64, and root. Firewall drops need 5.17
or newer; before that, refused connections are also only `LIKELY`. Reading recordings with `sennet why` works anywhere Sennet runs. No account is needed and
nothing leaves the machine.

## Use it

**While you reproduce a problem:**

```sh
sudo sennet watch
```

**To look back later,** run the recorder as a service, then ask:

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh -s -- --service
sudo sennet why --since 1h --port 5432
```

**When one server cannot settle it,** record on both, copy one file across and compare:

```sh
sudo sennet record -o client.jsonl     # on one server
sudo sennet record -o server.jsonl     # on the other
sennet why client.jsonl --peer server.jsonl
```

A full recording (100 MB by default) continues in a new file and keeps the previous one as `.1`. Copy
both; `sennet why` reads them together.

Stop both recorders after the failure, not before: a server is only ruled out if its recording covers
the whole connection. Keep both clocks synchronised (NTP); Sennet allows for two seconds of difference.

If you know a device on the path drops idle connections, say so: `--idle-timeout 60`. Otherwise Sennet
only recognises the documented 350-second AWS and 240-second Azure defaults.

## Read a verdict

| Label | Meaning |
|---|---|
| **PROVEN** | A kernel directly observed it |
| **LIKELY** | The recorded pattern fits this cause, but it was not observed directly |
| **UNPROVEN** | The cause was not observed; the next step says how to find out |

| Cause | One server | Both servers |
|---|---|---|
| Your own code reset the connection | Proven | Proven |
| The other server's code reset it | Unproven | Proven |
| The other server's process crashed or was killed | Unproven | Proven |
| Nothing was listening | Likely | Proven |
| A firewall on one of the servers | Its own only | Proven |
| The service's accept queue was full | On that server | Proven |
| Reusing a connection the other side had closed | Proven | Proven |
| A load balancer or NAT dropped an idle connection | Likely | Likely |
| Something in between reset it | Unproven | Proven |
| Large packets lost on the path (MTU) | Likely | Likely |
| No route to the destination | Proven | Proven |

Both ends are matched by TCP sequence numbers, so this normally works through NAT. A proxy or load
balancer that opens its own connection to the server is a real endpoint: compare each leg separately.

## Look up a problem

- [Connection reset by peer: who sent the RST?](https://sennet.vercel.app/docs/connection-reset-by-peer)
- [Idle connections dropped after 350 or 240 seconds](https://sennet.vercel.app/docs/idle-connection-dropped-350-seconds)
- [Connection refused: nothing listening, or a firewall?](https://sennet.vercel.app/docs/connection-refused)
- [Timeouts because the accept queue is full](https://sennet.vercel.app/docs/accept-queue-full)
- [Large packets disappear: MTU problems](https://sennet.vercel.app/docs/large-packets-mtu)
- [Reset after reusing a closed connection](https://sennet.vercel.app/docs/closed-connection-reused)

## Limits

- A device between the servers cannot be named, only placed there by ruling both servers out.
- Connections opened before recording began can be explained from one end only.
- An application that gives up on an *open* connection after its own timeout looks like a normal close.
- Packets dropped by XDP or traffic-control programs are not seen.
- "The other server reset it" names the process, not the line of code.
- UDP and QUIC are not covered.

## Privacy

Recordings contain addresses, ports, process names, sizes and times. They never contain packet
contents. Files are readable by root only.

## How it is tested

[`tests/failure_lab.py`](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py) breaks
real connections between isolated network namespaces, including NAT timeouts, killed processes and
full queues. It checks every verdict from both ends, from one end and from a single host, and requires
that a one-sided verdict is never wrong. It runs in CI on two kernel versions.
