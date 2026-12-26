# Reset after reusing a closed connection

The server closed an idle keep-alive connection, and the client's connection pool sent the next request on it anyway. The server no longer has that connection, so it answers with a reset, and the first request after a pause fails with `connection reset by peer`.

## Check it by hand

Capture the whole connection on the client:

```sh
sudo tcpdump -nn -i any 'tcp port 8080'
```

```text
{{lab:closed_connection_reused.tcpdump-client}}
```

Read the last four lines, looking at the flags:

1. `In ... [F.]`: the server closes its side.
2. `Out ... [.]`: the client's kernel acknowledges that. The program has not noticed yet.
3. `Out ... [P.]`: the program sends more data on the closed connection.
4. `In ... [R]`: the server resets it.

A close coming **in** before your data goes **out** is the sign. If there was a long silence and no close, a device on the path is more likely: see [idle connections dropped](/docs/idle-connection-dropped-350-seconds).

You can also look for connections waiting to be cleaned up on the client:

```sh
ss -tn state close-wait
```

These were closed by the other side, and the local program still holds them.

## Fix it

- **Make the client give up first.** Set the client pool's idle limit below the server's keep-alive timeout.
- **Check behind a proxy too.** The proxy is the client of your service, so your service's keep-alive timeout has to be longer than the proxy's.
- **Retry requests that are safe to repeat.** The close and the request can cross on the network, so no timeout setting removes this completely.

## How Sennet shows it

One recording, from the client, is enough:

```text
{{lab:closed_connection_reused.client}}
```

This is `PROVEN` from one side because the client's own kernel saw all three steps.

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}).

## What Sennet cannot tell

- It cannot say which setting or library kept the connection too long, only which process used it.
- If the close and the request crossed on the network, the verdict is `LIKELY`: the client could not have known.
- It does not say why the server closed the connection. An idle timeout is usual, but a restart looks the same from the client.
