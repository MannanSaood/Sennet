# Connections time out because the accept queue is full

The service is running and its port is open, but it does not call `accept()` fast enough, so its queue of finished connections fills up. Linux then drops new connection attempts without an answer, and clients see `connection timed out`.

## Check it by hand

All of this happens on the server.

**Is the queue full now?**

```sh
ss -ltn
```

```text
{{lab:accept_queue_full.ss}}
```

For a listening socket, `Recv-Q` is the number of connections waiting to be accepted and `Send-Q` is the limit. The queue is full when `Recv-Q` is above `Send-Q`. This test service set its limit to 0, which still leaves room for one.

**Has it overflowed?** The queue may only be full for moments, but the kernel keeps count:

```sh
nstat -az TcpExtListenOverflows TcpExtListenDrops
```

```text
{{lab:accept_queue_full.nstat}}
```

A number that grows while clients time out is your answer. It covers the whole machine or container, not one service.

## Fix it

1. **Find out why accepting is slow.** Usual reasons are blocked worker threads, a long garbage-collection pause, too little CPU, or a sudden burst after a restart.
2. **Then raise the limit.** It is the smaller of the backlog the program passes to `listen()` and [`net.core.somaxconn`](https://man7.org/linux/man-pages/man2/listen.2.html), which is 4096 since Linux 5.4 and 128 before. Raise both, and restart the service.

A longer queue absorbs bursts. It does not help a service that is always too slow.

## How Sennet shows it

Recorded on both servers:

```text
{{lab:accept_queue_full.both}}
```

The client alone only knows that nothing answered:

```text
{{lab:accept_queue_full.client}}
```

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}).

## What Sennet cannot tell

- It proves the queue was full, not why the program was slow to accept.
- It needs a recording from the server. From the client, a full queue looks the same as a firewall that drops.
- With `net.ipv4.tcp_abort_on_overflow` turned on, Linux resets these connections instead of dropping them. The failure lab does not cover that setting.
