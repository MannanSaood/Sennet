# Connection reset by peer: how to find out who sent the RST

`Connection reset by peer` means your machine received a TCP reset (RST) for an open connection. It does not mean the other server sent it: a load balancer, NAT gateway or firewall on the path can send one in the server's name.

## Check it by hand

Capture resets on **both** servers, before the failure happens again:

```sh
sudo tcpdump -nn -i any 'tcp[tcpflags] & tcp-rst != 0'
```

Then compare the two captures.

**The other server sent it** if its own capture shows the reset going `Out`. On the client:

```text
{{lab:server_resets.tcpdump-client}}
```

On the server:

```text
{{lab:server_resets.tcpdump-server}}
```

**Something in between sent it** if the client's capture shows a reset coming `In` and the server's capture shows nothing. This is the client; the server's capture was empty:

```text
{{lab:path_resets.tcpdump-client}}
```

The source address says `10.13.2.2`, the server. The server never sent it.

If you can only reach one server, `nstat -az TcpOutRsts` counts the resets that server sends. A count that does not move during a failure points away from it.

## How Sennet shows it

Record on both servers, then compare:

```sh
sudo sennet record -o client.jsonl     # on one server
sudo sennet record -o server.jsonl     # on the other
sennet why client.jsonl --peer server.jsonl
```

When the server's own program ended the connection:

```text
{{lab:server_resets.both}}
```

When neither server did:

```text
{{lab:path_resets.both}}
```

With only the client's recording, there is no proof either way, and Sennet says so:

```text
{{lab:server_resets.client}}
```

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}).

## What Sennet cannot tell

- It cannot name the device in between. It places it there by ruling both servers out.
- It names the process that sent the reset, not the line of code. Common reasons are closing a socket with unread data and `SO_LINGER` set to 0.
- A server is only ruled out if its recording covers the whole connection. Start both recorders first and stop them after the failure.
- A proxy or load balancer that opens its own connection to the server is a real endpoint. Compare each leg separately.

If the reset follows a quiet period, see [idle connections dropped after 350 seconds](/docs/idle-connection-dropped-350-seconds). If it hits the first request after a pause, see [reset after reusing a closed connection](/docs/closed-connection-reused).
