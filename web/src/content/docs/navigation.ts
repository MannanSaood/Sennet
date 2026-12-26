import type { LadderName } from '@/components/marketing/Ladder';

export type DocEntry = {
  slug: string;
  /** Short name, for menus. */
  title: string;
  /** Browser and search title, when the short name is not enough. */
  headTitle?: string;
  section: string;
  /** One line on what the page covers. The search box reads it too. */
  summary: string;
  /** What a search result shows. */
  description: string;
  /** The drawing beside the short answer. */
  ladder?: LadderName;
  /** False keeps the page out of search engines. */
  index?: boolean;
  video?: { poster: string; mp4: string; webm: string; captions: string; duration: string; chapters: { time: string; label: string }[]; ready: boolean };
};

export const docPath = (slug: string) => slug === 'introduction' ? '/docs' : `/docs/${slug}`;

export const docsNavigation: DocEntry[] = [
  { slug: 'introduction', title: 'Start here', headTitle: 'Sennet documentation: TCP connection failure troubleshooting on Linux', section: 'Sennet', summary: 'What Sennet does and where to begin.', description: 'Start here to find out why a TCP connection was reset, refused, dropped or timed out on Linux, with one command and no account.' },
  { slug: 'installation', title: 'Install', headTitle: 'Install Sennet on Linux', section: 'Sennet', summary: 'One command. No account, API key or server.', description: 'Install the sennet command on Linux 5.8 or newer, x86-64 or ARM64, run the background recorder, or remove it again.' },
  { slug: 'connection-failures', title: 'Connection failures guide', headTitle: 'TCP connection failures: record, compare and read the verdict', section: 'Sennet', summary: 'How to record, compare and read a verdict.', description: 'How to record TCP connection failures with eBPF, compare both servers, and read PROVEN, LIKELY and UNPROVEN verdicts for resets, refusals and timeouts.' },
  { slug: 'cli', title: 'Commands', headTitle: 'Sennet commands: watch, record and why', section: 'Sennet', summary: 'Every command, and what it is for.', description: 'Reference for sennet watch, sennet record and sennet why, plus the commands used only by the optional platform agent.' },

  { slug: 'connection-reset-by-peer', ladder: 'reset', title: 'Connection reset by peer', headTitle: 'Connection reset by peer: how to find out who sent the TCP RST', section: 'Problems', summary: 'Find out who sent the RST.', description: 'Connection reset by peer means a TCP RST arrived, not who sent it. Check both servers with tcpdump, or let Sennet compare them and name the sender.' },
  { slug: 'idle-connection-dropped-350-seconds', ladder: 'idle', title: 'Idle connection dropped', headTitle: 'Idle connections dropped after 350 seconds (AWS) or 240 seconds (Azure)', section: 'Problems', summary: 'NAT gateways and load balancers forget quiet connections.', description: 'AWS NAT gateways and Network Load Balancers drop idle connections after 350 seconds by default, Azure Load Balancer after 240. How to confirm it and fix it with keepalive.' },
  { slug: 'connection-refused', ladder: 'refused', title: 'Connection refused', headTitle: 'Connection refused: nothing listening, or a firewall?', section: 'Problems', summary: 'Two causes, one error message.', description: 'Connection refused can mean nothing is listening, or that a firewall rejected you. How to find the cause with ss and tcpdump, and how Sennet proves which it was.' },
  { slug: 'accept-queue-full', ladder: 'queue', title: 'Accept queue full', headTitle: 'Connections time out because the accept queue is full', section: 'Problems', summary: 'The service is up, but not accepting.', description: 'New connections time out while the service is running? Its accept queue may be full. Check it with ss and nstat ListenOverflows, then fix the backlog.' },
  { slug: 'large-packets-mtu', ladder: 'mtu', title: 'Large packets disappear', headTitle: 'Large packets disappear: MTU problems and how to find them', section: 'Problems', summary: 'Small requests work, large ones hang.', description: 'The connection opens and small requests work, but large ones hang. How to find an MTU black hole with ping and ss, and how Sennet recognises one.' },
  { slug: 'closed-connection-reused', ladder: 'reuse', title: 'Closed connection reused', headTitle: 'Connection reset after reusing a closed keep-alive connection', section: 'Problems', summary: 'The first request after a pause fails.', description: 'A connection pool sends a request on a connection the server has already closed, and gets a reset. How to see it in tcpdump and fix the keep-alive timeouts.' },
  { slug: 'compare', title: 'Compared with other tools', headTitle: 'Sennet compared with tcpdump, Wireshark, Retina and Inspektor Gadget', section: 'Problems', summary: 'And when to use the other one.', description: 'How Sennet compares with tcpdump, Wireshark, Retina and Inspektor Gadget for TCP troubleshooting, with sources, and when each of them is the better choice.' },

  { slug: 'quickstart', title: 'Platform quickstart', headTitle: 'Platform quickstart: run it locally and send telemetry', section: 'Optional platform', summary: 'Run locally and send real or explicit evaluation telemetry.', description: 'Run the optional Sennet platform on your own machine and send it OpenTelemetry data or a labelled evaluation fixture.' },
  { slug: 'overview-video', title: 'Two-minute overview', section: 'Optional platform', summary: 'A compact product tour with transcript and chapter metadata.', description: 'The plan and transcript for a two-minute tour of the optional platform.', index: false, video: { poster: '/brand/sennet-og-lockup.svg', mp4: '/media/docs/sennet-two-minute-overview.mp4', webm: '/media/docs/sennet-two-minute-overview.webm', captions: '/media/docs/sennet-two-minute-overview.en.vtt', duration: '02:00', ready: false, chapters: [{ time: '00:00', label: 'One connected investigation' }, { time: '00:34', label: 'Follow a distributed trace' }, { time: '01:08', label: 'Agent and financial evidence' }, { time: '01:40', label: 'Build a dashboard' }] } },
  { slug: 'infrastructure', title: 'Infrastructure walkthrough', headTitle: 'Platform walkthrough: infrastructure', section: 'Optional platform', summary: 'Explore services, traces, metrics, logs, and network evidence.', description: 'Explore services, traces, metrics, logs and network flows in the optional Sennet platform without losing your scope.' },
  { slug: 'distributed-trace', title: 'Distributed trace', headTitle: 'Platform walkthrough: distributed trace', section: 'Optional platform', summary: 'Move from an error to its bounded trace and dependencies.', description: 'Move from an error to its trace and dependencies in the optional Sennet platform.' },
  { slug: 'agent-runs', title: 'Multi-agent runs', headTitle: 'Platform walkthrough: multi-agent runs', section: 'Optional platform', summary: 'Read handoffs, retries, cost, and critical paths.', description: 'Read agent handoffs, retries, cost and critical paths in the optional Sennet platform.' },
  { slug: 'financial-settlement', title: 'Financial settlement', headTitle: 'Platform walkthrough: financial settlement', section: 'Optional platform', summary: 'Inspect exact values, sequence gaps, and event-time delay.', description: 'Inspect exact values, sequence gaps and event-time delay for financial events in the optional Sennet platform.' },
  { slug: 'dashboards', title: 'Build a dashboard', headTitle: 'Build a dashboard in the Sennet platform', section: 'Optional platform', summary: 'Compose, version, and persist synchronized panels.', description: 'Compose, version and save dashboards with synchronized panels in the optional Sennet platform.' },
  { slug: 'monitors', title: 'Create a monitor', headTitle: 'Create a monitor in the Sennet platform', section: 'Optional platform', summary: 'Persist threshold and SLO definitions.', description: 'Create threshold and SLO monitors in the optional Sennet platform.' },
  { slug: 'metrics', title: 'Metrics and querying', headTitle: 'Metrics and querying in the Sennet platform', section: 'Optional platform', summary: 'Aggregation, distributions, rates, and limits.', description: 'How the optional Sennet platform aggregates metrics, and the limits its queries apply.' },
  { slug: 'architecture', title: 'Platform architecture', headTitle: 'Sennet platform architecture', section: 'Optional platform', summary: 'Durability, trust, storage, and query boundaries.', description: 'How the optional Sennet platform ingests, stores and queries telemetry, and what each boundary guarantees.' },
  { slug: 'configuration', title: 'Configuration', headTitle: 'Configure the Sennet platform', section: 'Optional platform', summary: 'Identity, deployment, migration, and recovery.', description: 'Configure sign-in, keys, deployment, migration and recovery for the optional Sennet platform.' },
  { slug: 'ebpf', title: 'eBPF collection', headTitle: 'eBPF collection in the Sennet platform agent', section: 'Optional platform', summary: 'Linux collection capabilities and limits.', description: 'What the optional platform agent collects with eBPF on Linux, which probes are experimental, and why.' },
  { slug: 'api', title: 'API contracts', headTitle: 'Sennet platform API', section: 'Optional platform', summary: 'Authenticated endpoints and event schema.', description: 'Authenticated endpoints and the event schema of the optional Sennet platform.' },
];
