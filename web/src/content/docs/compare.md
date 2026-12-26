# Sennet compared with tcpdump, Wireshark, Retina and Inspektor Gadget

Sennet answers one question: who ended this TCP connection, and how sure can we be? The other tools do much more, and for most other questions they are the better choice.

## At a glance

| Tool | What it gives you | Choose it when |
|---|---|---|
| **Sennet** | A named cause for each failed TCP connection, with evidence and a confidence label | You need to know who reset, refused or dropped a connection, possibly after the fact |
| **tcpdump** | The packets themselves, filtered, on screen or in a file | You need the actual packets, or a protocol other than TCP |
| **Wireshark** | Packets decoded in detail, in a graphical program | You need to see inside a protocol, or study performance |
| **Retina** | Network metrics and captures across a Kubernetes cluster | You want cluster-wide dashboards and alerts |
| **Inspektor Gadget** | Live kernel events from Kubernetes nodes and Linux hosts | You want raw events with pod names, for networking and much else |

## tcpdump

tcpdump [prints packets that match a filter, saves them to a file with `-w` and reads them back with `-r`](https://www.tcpdump.org/manpages/tcpdump.1.html). Its [filters](https://www.tcpdump.org/manpages/pcap-filter.7.html) cover many protocols and can select single TCP flags such as `tcp-rst`.

**tcpdump is better** when you need the packet contents, when the problem is UDP, DNS or ARP, or when the machine cannot run Sennet. It is also already installed on many servers.

**Sennet is better** when nobody was capturing at the time, or when you do not want to match two captures by hand. It also sees what is not in the packets: [a firewall reject and a closed port look the same in tcpdump](/docs/connection-refused).

## Wireshark

Wireshark [shows packets with very detailed protocol information](https://www.wireshark.org/docs/wsug_html_chunked/ChapterIntroduction.html) and runs on [Windows, macOS, Linux and BSD](https://www.wireshark.org/docs/wsug_html_chunked/ChIntroPlatforms.html). It [flags retransmissions, zero windows and similar TCP events](https://www.wireshark.org/docs/wsug_html_chunked/ChAdvTCPAnalysis.html). Its manual calls this expert information [a starting point for investigation](https://www.wireshark.org/docs/wsug_html_chunked/ChAdvExpert.html), not a conclusion.

**Wireshark is better** for slow connections rather than broken ones, for reading application protocols, and for captures someone sends you.

**Sennet is better** when you want an answer on the server itself, without a capture file or packet contents leaving it.

## Retina

Retina is [an open-source network observability platform for Kubernetes](https://retina.sh/docs/Introduction/intro/), on Linux and Windows nodes. It provides continuous metrics and on-demand captures. Its Linux plugins [count dropped packets by reason](https://retina.sh/docs/Metrics/plugins/Linux/dropreason), including firewall rules, and [measure retransmissions](https://retina.sh/docs/Metrics/plugins/Linux/tcpretrans).

**Retina is better** for watching a whole cluster over time, for trends and alerts, and for Windows nodes. Sennet has none of these.

**Sennet is better** for explaining one failed connection, and for servers outside Kubernetes.

## Inspektor Gadget

Inspektor Gadget is [a set of tools for inspecting Kubernetes clusters and Linux hosts](https://inspektor-gadget.io/docs/latest/). Its [`trace_tcpdrop`](https://inspektor-gadget.io/docs/latest/gadgets/trace_tcpdrop) gadget shows each TCP packet the kernel drops with the kernel's reason, on Linux 6.1 or newer. [`trace_tcp`](https://inspektor-gadget.io/docs/latest/gadgets/trace_tcp) shows connects, accepts and closes, and can show only the ones that failed.

**Inspektor Gadget is better** when you work in Kubernetes and want events tied to pods, when you want the kernel's own drop reason, or when the question is not about networking.

**Sennet is better** when you want those events joined into one verdict per connection, on kernels from 5.8, or when you need to compare two servers.

## What we checked

We read the pages linked above on 26 December 2026. In them we did not find a feature in Retina or Inspektor Gadget that compares two hosts to say who sent a reset. They may have one that we missed. If something here is wrong or out of date, please [open an issue](https://github.com/MannanSaood/Sennet/issues).

Sennet has its own limits: it covers TCP on Linux only, it cannot name a device between two servers, and it has not been tested on real ARM64 machines, on kernels older than 6.8, or behind real cloud load balancers.
