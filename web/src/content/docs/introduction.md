# Sennet documentation

Sennet finds out why a TCP connection was reset, refused, dropped or timed out. It uses eBPF to record how connections end, inside the Linux kernel, and tells you the cause, the evidence and the fix. If it cannot prove it, it says so.

```sh
curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh
sudo sennet watch
```

It needs Linux 5.8 or newer. There is no account, API key or server, and nothing leaves the machine.

## Start from the error

| What you see | Read |
|---|---|
| `connection reset by peer` | [Who sent the RST?](/docs/connection-reset-by-peer) |
| A connection breaks after sitting idle | [Dropped after 350 seconds (AWS) or 240 seconds (Azure)](/docs/idle-connection-dropped-350-seconds) |
| `connection refused` | [Nothing listening, or a firewall?](/docs/connection-refused) |
| `connection timed out`, but the service is running | [The accept queue is full](/docs/accept-queue-full) |
| Small requests work, large ones hang | [MTU problems](/docs/large-packets-mtu) |
| The first request after a pause fails | [A closed connection was reused](/docs/closed-connection-reused) |

## Or learn the tool

- [Install](/docs/installation) the command, or the background recorder.
- [The guide](/docs/connection-failures) explains how to record, compare both servers and read a verdict.
- [Commands](/docs/cli) lists every option.
- [Compared with other tools](/docs/compare) says when tcpdump, Wireshark, Retina or Inspektor Gadget is the better choice.

## The optional platform

The repository also holds a self-hosted server and web workspace. You do not need it for connection failures, and it does not show them yet. It is an evaluation build, not production-ready. See [the platform](/platform).
