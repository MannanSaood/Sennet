<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="web/public/brand/sennet-wordmark-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="web/public/brand/sennet-wordmark-light.svg">
    <img src="web/public/brand/sennet-wordmark-light.svg" width="340" alt="Sennet">
  </picture>

  <h1>Find out who killed your connection</h1>
  <p>Sennet records how TCP connections end, inside the Linux kernel, and tells you<br>the cause, the evidence and the fix. If it cannot prove it, it says so.</p>

  <p>
    <a href="https://sennet.vercel.app">Website</a> ·
    <a href="docs/connection-failures.md">Guide</a> ·
    <a href="tests/failure_lab.py">Failure lab</a> ·
    <a href="docs/architecture.md">How it works</a> ·
    <a href="docs/contributing.md">Contributing</a>
  </p>
</div>

```console
$ sennet why client.jsonl --peer server.jsonl
2026-12-26 13:39:38  python3  10.20.1.2:52684 -> 10.20.2.2:8080
  [LIKELY] A device between the two servers dropped the idle connection
    - this host received a reset
    - 'server' recorded the whole connection and never sent a reset
    - the connection was silent for 352s, past the 350s AWS NAT/NLB and 240s Azure Load Balancer defaults
  Next: Set TCP keepalive, or the client pool's idle limit, below the shortest idle timeout on the path.
```

That is real output from the [failure lab](tests/failure_lab.py): a NAT that forgets idle connections after
350 seconds, recorded on both servers.

## Try it

On Linux 5.8 or newer (x86-64 or ARM64):

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
sudo sennet watch
```

No account, no API key, no server: nothing leaves the machine.

## Start from what you see

- [Connection reset by peer](https://sennet.vercel.app/docs/connection-reset-by-peer): find out who sent the TCP RST
- [Idle connection dropped after 350 seconds](https://sennet.vercel.app/docs/idle-connection-dropped-350-seconds): AWS NAT gateways and load balancers
- [Connection refused](https://sennet.vercel.app/docs/connection-refused): nothing listening, or a firewall
- [Connection timed out while the service is up](https://sennet.vercel.app/docs/accept-queue-full): a full accept queue
- [Small requests work, large ones hang](https://sennet.vercel.app/docs/large-packets-mtu): an MTU problem
- [The first request after a pause fails](https://sennet.vercel.app/docs/closed-connection-reused): a closed connection reused

Each page also shows how to check by hand with `ss`, `tcpdump` or `nstat`. For other jobs, see
[when tcpdump, Wireshark, Retina or Inspektor Gadget is the better choice](https://sennet.vercel.app/docs/compare).

## Why use it

- **An answer, not a packet dump.** Resets, refusals, timeouts, firewall drops, full accept queues,
  oversized packets, idle timeouts and crashed processes each get a named cause and a next step.
- **History from before the failure.** Every connection keeps a short flight recording in the kernel, so
  the evidence already exists when it breaks. Add `--service` to the installer to keep recording.
- **Both ends compared.** Give it a recording from each server and it can prove which one ended the
  connection, or that neither did. This normally works through NAT.
- **Honest about doubt.** Every verdict is `PROVEN`, `LIKELY` or `UNPROVEN`.

## Commands

| Command | What it does |
|---|---|
| `sudo sennet watch` | Explains failures as they happen |
| `sudo sennet record -o file.jsonl` | Records how connections end, for later |
| `sennet why file.jsonl` | Explains the failures in a recording |
| `sennet why a.jsonl --peer b.jsonl` | Compares recordings from both servers |
| `sudo sennet why --since 1h --port 5432` | Searches what the background service recorded |

To install the background recorder, pass `--service`. To remove everything except your recordings, pass
`--uninstall`:

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh -s -- --service
```

## What it cannot do

- It cannot name a device between two servers, only place it there by ruling both servers out.
- It covers TCP, not UDP or QUIC.
- Firewall drops need Linux 5.17 or newer.
- It has not been tested on real ARM64 machines, on kernels older than 6.8, or behind real cloud load balancers.

The [guide](docs/connection-failures.md) lists every cause and how certain Sennet can be about it. The
[failure lab](tests/failure_lab.py) breaks real connections 19 ways and checks each verdict in CI.

## Repository map

| Path | Purpose |
|---|---|
| [`agent/`](agent/) | The `sennet` command (Rust) and its kernel probes (C) |
| [`tests/failure_lab.py`](tests/failure_lab.py) | Real broken connections, with the expected verdicts |
| [`docs/`](docs/) | Guides and engineering records |
| [`backend/`](backend/), [`web/`](web/), [`sdk/`](sdk/), [`deploy/`](deploy/) | The optional platform, below |

See [contributing](docs/contributing.md) to build and test it.

## The optional platform

This repository also holds a self-hosted server and web workspace for traces, logs, metrics, agent runs
and financial events. **You do not need it for connection failures**, and it does not show them yet. It is
an evaluation build, not production-ready. See the [platform guide](docs/platform.md) and its
[current status](docs/implementation-status.md).

## License

[Apache License 2.0](LICENSE). The kernel probes in `agent/connection-probes` are GPL-2.0-only or
BSD-2-Clause, at your choice, because Linux requires a GPL-compatible license for them.

---

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="web/public/brand/sennet-symbol-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="web/public/brand/sennet-symbol-light.svg">
    <img src="web/public/brand/sennet-symbol-light.svg" width="48" alt="Sennet signal aperture">
  </picture>
  <p><strong>If it cannot prove it, it says so.</strong></p>
</div>
