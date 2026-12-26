# Connection refused: nothing listening, or a firewall?

`Connection refused` means the attempt was actively rejected, either because no program was listening on that address and port or because a firewall is set to reject. A firewall that silently *drops* gives a timeout instead, so a refusal at least tells you something answered.

## Check it by hand

**On the server, is anything listening?**

```sh
ss -ltn
```

With nothing listening, only the header is left:

```text
{{lab:nothing_listening.ss}}
```

If your service is listed, look at its local address. A service on `127.0.0.1:8080` refuses connections from other machines; it has to listen on `0.0.0.0`, `[::]` or the server's own address.

**On either side, what came back?**

```sh
sudo tcpdump -nn -i any 'tcp port 8080 or icmp'
```

A reset straight after the first packet looks like this on the server, when nothing is listening:

```text
{{lab:nothing_listening.tcpdump-server}}
```

And this is a service that **is** running, behind a firewall rule that rejects with a reset:

```text
{{lab:server_firewall_rejects.tcpdump-server}}
```

The two are the same. `tcpdump` cannot separate them, so check the rules as well, with `sudo nft list ruleset` or `sudo iptables -L -n -v`. An ICMP "port unreachable" reply instead of a reset almost always means a firewall rule.

## How Sennet shows it

Sennet sees inside the kernel that sent the answer, so with a recording from both servers it can tell them apart. Nothing listening:

```text
{{lab:nothing_listening.both}}
```

A firewall:

```text
{{lab:server_firewall_rejects.both}}
```

With only the client's recording it cannot, and the verdict drops to `LIKELY`:

```text
{{lab:server_firewall_rejects.client}}
```

If the firewall drops instead, the client sees a timeout. The server's recording still names it:

```text
{{lab:server_firewall_drops.both}}
```

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}).

## What Sennet cannot tell

- It cannot say which firewall rule matched, only which server's firewall it was.
- Seeing firewall drops needs Linux 5.17 or newer. On older kernels a refused connection is only `LIKELY`.
- It does not see packets dropped by XDP or traffic-control programs, which some container networks use.
- A cloud security group or a firewall appliance is not on either server. Sennet can only rule the two servers out.
