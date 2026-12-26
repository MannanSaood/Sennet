# Large packets disappear: MTU problems

Small requests work and large ones hang because a link on the path carries smaller packets than your server sends, and the ICMP message that should report it is blocked. Tunnels, VPNs and container networks are the usual places, since each one takes some bytes from every packet.

## Check it by hand

**Send one large packet that may not be split.** 1472 bytes of data plus 28 bytes of headers makes 1500, the usual Ethernet size:

```sh
ping -M do -c 2 -s 1472 10.15.2.2
```

```text
{{lab:large_packets_lost.ping-1472}}
```

A smaller one gets through:

```text
{{lab:large_packets_lost.ping-1200}}
```

Try sizes in between to find the limit, then add 28 to get the path's MTU. If every size fails, ping itself is probably blocked and this test says nothing.

**Look at a connection while it hangs:**

```sh
ss -tin dport = :8080
```

```text
{{lab:large_packets_lost.ss}}
```

The connection is open and small messages were acknowledged. But 20,000 bytes are stuck in `Send-Q`, `backoff:3` means they were resent three times without an answer, and `pmtu:1500` shows that Linux still believes full-size packets fit.

## Fix it

- **Allow the ICMP message** "fragmentation needed" (IPv6: "packet too big") through every firewall on the path. Then Linux adjusts by itself.
- **Or lower the MTU** on the interface that leads into the tunnel.
- **Or limit the segment size** on the router: `iptables -t mangle -A FORWARD -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu`.
- **As a safety net,** [`net.ipv4.tcp_mtu_probing=1`](https://docs.kernel.org/networking/ip-sysctl.html) makes Linux try smaller packets when it suspects this problem.

## How Sennet shows it

In this run a router dropped every packet above 1300 bytes and told nobody:

```text
{{lab:large_packets_lost.client}}
```

One recording is enough. The second server adds nothing here, because the packets never reach it.

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}).

## What Sennet cannot tell

- It never sees the packet being dropped, so this verdict is `LIKELY`, never `PROVEN`. It rests on a pattern: small messages were answered and only large packets were not.
- It cannot say which link has the smaller MTU, or what the MTU is. Use `ping` as above, or `tracepath`.
