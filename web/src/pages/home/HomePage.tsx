import { Link } from 'react-router-dom';
import { SiteFrame } from '@/components/layout/SiteFrame';
import { Certainty } from '@/components/marketing/Certainty';
import { InstallCommand } from '@/components/marketing/InstallCommand';
import { Ladder, type LadderName } from '@/components/marketing/Ladder';
import { TransmissionTimeline } from '@/components/marketing/TransmissionTimeline';
import { Verdict } from '@/components/marketing/Verdict';
import { REPOSITORY } from '@/lib/pages';
import idle from '@/content/lab/idle_350s.both.txt?raw';

const problems: [LadderName, string, string, string][] = [
  ['reset', 'connection-reset-by-peer', 'Connection reset by peer', 'Who sent the TCP RST: their code, a crashed process, or something between the two servers?'],
  ['idle', 'idle-connection-dropped-350-seconds', 'It breaks after sitting idle', 'An AWS NAT gateway or Network Load Balancer drops idle connections after 350 seconds by default, and Azure Load Balancer after 240.'],
  ['refused', 'connection-refused', 'Connection refused', 'Nothing was listening, or a firewall answered for the service. The error looks the same.'],
  ['queue', 'accept-queue-full', 'Connection timed out while the service is up', 'The service accepts connections too slowly, its queue fills, and the kernel drops new ones without a word.'],
  ['mtu', 'large-packets-mtu', 'Small requests work, large ones hang', 'Packets above the path MTU disappear, and the message that should say so is blocked.'],
  ['reuse', 'closed-connection-reused', 'The first request after a pause fails', 'The server had already closed the connection, and the client’s pool used it anyway.'],
];

export function HomePage() {
  return <SiteFrame>
    <main id="main">
      <section className="hero" aria-labelledby="hero-title">
        <div className="hero__copy">
          <h1 id="hero-title">Find out who killed your connection</h1>
          <p>
            <strong>Connection reset by peer</strong> and <strong>connection timed out</strong> say what
            happened, not who did it. Sennet records how TCP connections end, inside the Linux kernel, and
            tells you the cause, the evidence and the fix. If it cannot prove it, it says so.
          </p>
          <InstallCommand />
          <p className="hero__note">Linux 5.8 or newer. No account, no API key, no server: nothing leaves the machine.</p>
        </div>
        <Ladder name="hero" className="is-drawn" />
      </section>

      <figure className="verdict">
        <figcaption>
          <p>What Sennet says about the failure drawn above.</p>
          <p>This is real output from the <a href={`${REPOSITORY}/blob/main/tests/failure_lab.py`}>failure lab</a>: a NAT that forgets idle connections after 350 seconds, recorded on both servers.</p>
          <p><Link to="/docs/connection-failures">Read the guide</Link></p>
        </figcaption>
        <pre><Verdict command="sennet why client.jsonl --peer server.jsonl" output={idle.trim()} /></pre>
      </figure>

      <section className="band" aria-labelledby="problems-title">
        <h2 id="problems-title">Connection refused, reset or timed out? Find the cause</h2>
        <p className="band__intro">Start from what you see. Each page gives the short answer, how to check by hand with standard Linux tools, and what Sennet adds.</p>
        <ul className="problems">
          {problems.map(([drawing, slug, title, detail]) => <li key={slug}>
            <Link to={`/docs/${slug}`}>
              <Ladder name={drawing} full />
              <h3>{title}</h3>
              <p>{detail}</p>
            </Link>
          </li>)}
        </ul>
      </section>

      <section className="band band--split" aria-labelledby="how-title">
        <div>
          <h2 id="how-title">eBPF TCP troubleshooting without reading packets</h2>
          <p>Small eBPF probes in the kernel note how each connection opens, waits, retries and ends. They never record packet contents.</p>
        </div>
        <dl className="points">
          <div><dt>The evidence is from before the failure</dt><dd>Every connection keeps a short flight recording, so you do not have to reproduce the problem with a capture running.</dd></div>
          <div><dt>Both servers can be compared</dt><dd>Give it a recording from each end and it can prove which one ended the connection, or that neither did. This normally works through NAT.</dd></div>
          <div><dt>You get a cause and a next step</dt><dd>Resets, refusals, timeouts, firewall drops, full accept queues, oversized packets, idle timeouts and crashed processes each get a named cause.</dd></div>
        </dl>
      </section>

      <section className="doubt" aria-labelledby="doubt-title">
        <div className="band">
          <h2 id="doubt-title">If it cannot prove it, it says so.</h2>
          <p className="band__intro">Every verdict carries one of three labels.</p>
          <dl className="labels">
            <div><dt><Certainty level="PROVEN" /></dt><dd>A kernel directly observed it.</dd></div>
            <div><dt><Certainty level="LIKELY" /></dt><dd>The recorded pattern fits this cause, but it was not observed directly.</dd></div>
            <div><dt><Certainty level="UNPROVEN" /></dt><dd>The cause was not observed. The next step says how to find out.</dd></div>
          </dl>
          <div className="limits">
            <h3>What it cannot do</h3>
            <ul>
              <li>It cannot name a device between two servers, only place it there by ruling both servers out.</li>
              <li>It covers TCP, not UDP or QUIC.</li>
              <li>Firewall drops need Linux 5.17 or newer.</li>
              <li>It has not been tested on real ARM64 machines, on kernels older than 6.8, or behind real cloud load balancers.</li>
              <li>For anything that needs the packets themselves, use tcpdump or Wireshark. <Link to="/docs/compare">See when another tool is the better choice</Link></li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band band--split" id="install" aria-labelledby="install-title">
        <div>
          <h2 id="install-title">Install it and watch</h2>
          <p>One program, on x86-64 or ARM64. <Link to="/docs/installation">All install options</Link></p>
        </div>
        <div className="install-steps">
          <InstallCommand />
          <dl>
            <div><dt>Explain failures as they happen</dt><dd><code>sudo sennet watch</code></dd></div>
            <div><dt>Record on each server, for later</dt><dd><code>sudo sennet record -o client.jsonl</code></dd></div>
            <div><dt>Compare the two recordings</dt><dd><code>sennet why client.jsonl --peer server.jsonl</code></dd></div>
          </dl>
        </div>
      </section>

      <section className="also" aria-labelledby="platform-title">
        <div>
          <h2 id="platform-title">The optional platform</h2>
          <p>The repository also holds a self-hosted server and web workspace for traces, logs, metrics, agent runs and financial events. You do not need it for connection failures, and it does not show them yet. It is an evaluation build, not production-ready.</p>
          <p><Link to="/platform">See the platform</Link></p>
        </div>
        <figure className="view-card">
          <header><span>Transmission timeline</span><b>Demonstration</b></header>
          <TransmissionTimeline />
        </figure>
      </section>
    </main>
  </SiteFrame>;
}
