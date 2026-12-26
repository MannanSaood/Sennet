# Idle connections dropped after 350 seconds (AWS) or 240 seconds (Azure)

NAT gateways and load balancers forget connections that carry no traffic: by default after 350 seconds on an AWS NAT gateway or Network Load Balancer, and after 4 minutes on Azure Load Balancer. Neither server is told, so the next request on that connection is reset or never answered; send TCP keepalives more often than the timeout to prevent it.

## The documented timeouts

| Device | Default idle timeout | What happens next |
|---|---|---|
| [AWS NAT gateway](https://docs.aws.amazon.com/vpc/latest/userguide/nat-gateway-troubleshooting.html) | 350 seconds | Returns an RST when the connection is used again |
| [AWS Network Load Balancer](https://docs.aws.amazon.com/elasticloadbalancing/latest/network/network-load-balancers.html), TCP | 350 seconds, adjustable from 60 to 6000 | The client receives an RST when either side sends data |
| [AWS Application Load Balancer](https://docs.aws.amazon.com/elasticloadbalancing/latest/application/edit-load-balancer-attributes.html) | 60 seconds, adjustable from 1 to 4000 | It is a real endpoint of the connection, so check each leg separately |
| [Azure Load Balancer](https://learn.microsoft.com/en-us/azure/load-balancer/load-balancer-tcp-idle-timeout) | 4 minutes, adjustable | [Drops the connection silently](https://learn.microsoft.com/en-us/azure/load-balancer/load-balancer-tcp-reset), unless TCP reset is turned on |
| [Azure NAT Gateway](https://learn.microsoft.com/en-us/azure/nat-gateway/nat-gateway-resource) | 4 minutes, adjustable to 120 | Sends an RST when traffic arrives on the dropped connection |

[AWS security groups](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/security-group-connection-tracking.html) also track connections. On most Nitro v6 instance types they forget an idle one after 350 seconds too.

## Check it by hand

**Is the connection idle without keepalives?** List open connections with their timers:

```sh
ss -tno state established
```

A connection that sends keepalives shows `timer:(keepalive,...)`. This one does not, so nothing will keep it alive:

```text
{{lab:idle_350s.ss}}
```

**Is the silence always the same length?** Run `tcpdump` on the client and compare the time of the failure with the last packet before it. Failures that only follow 350 seconds or more of silence point to AWS; 240 or more, to Azure.

**On AWS,** the NAT gateway's [`IdleTimeoutCount` metric](https://docs.aws.amazon.com/vpc/latest/userguide/metrics-dimensions-nat-gateway.html) in CloudWatch counts connections that went idle.

## Fix it

Turn on TCP keepalive in your client, database driver or connection pool, with an interval below the shortest timeout on the path. Closing idle pooled connections sooner works too.

On Linux, [the first keepalive is sent after two hours](https://docs.kernel.org/networking/ip-sysctl.html) by default, which is far too late here. This lowers it for programs that already turn keepalive on:

```sh
sudo sysctl -w net.ipv4.tcp_keepalive_time=120
```

It does nothing for programs that do not set `SO_KEEPALIVE`.

## How Sennet shows it

In this run a NAT between two hosts forgot idle connections after 350 seconds and answered with a reset, as AWS documents. Both ends were recorded:

```text
{{lab:idle_350s.both}}
```

In this one it forgot them after 240 seconds and dropped the packets silently, which is Azure Load Balancer's default:

```text
{{lab:idle_240s.both}}
```

The output on this page is real. It comes from the [failure lab](https://github.com/MannanSaood/Sennet/blob/main/tests/failure_lab.py), which breaks real connections between isolated network namespaces ({{lab:about}}). The NAT was Linux, configured with those timeouts. Sennet has not been tested behind a real AWS or Azure device.

## What Sennet cannot tell

- It cannot name the device, and it never saw it forget the connection. That is why this verdict is `LIKELY` and not `PROVEN`.
- It only recognises the 350-second and 240-second defaults on its own. If you know of another timeout on the path, say so with `--idle-timeout 60`.
- It explains the connection once something fails. An idle connection that nobody uses again fails silently, and there is nothing to report.
