import { Link } from 'react-router-dom';
import { SiteFrame } from '@/components/layout/SiteFrame';
import { EvidenceJourney } from '@/components/marketing/EvidenceJourney';
import { HeroEvidenceAperture } from '@/components/marketing/HeroEvidenceAperture';
import { TransmissionTimeline } from '@/components/marketing/TransmissionTimeline';

const capabilities = [
  ['Infrastructure & apps', 'Traces, logs, metrics, service dependencies', 'Available'],
  ['Autonomous systems', 'Runs, handoffs, retries, token and cost provenance', 'Available'],
  ['Financial operations', 'Exact decimals, sequence gaps, lifecycle inspection', 'Bounded'],
  ['Network telemetry', 'Linux traffic counters and flow observations', 'Linux'],
  ['Streaming data plane', 'Kafka ingestion and ClickHouse analytics', 'Evaluation'],
  ['High availability', 'Replicated, multi-region production topology', 'Not established'],
];

const route = [
  ['Collect', 'OTLP + domain events', 'Persistent queues'],
  ['Admit', 'Authenticated gateway', 'Bounded validation'],
  ['Process', 'Durable event log', 'At-least-once'],
  ['Investigate', 'ClickHouse + query service', 'Tenant + time bounded'],
];

const pipeline: [string, number][] = [['accepted', 100], ['validated', 96], ['queued', 92], ['processed', 88], ['stored', 88], ['queried', 84]];

export function PlatformPage() {
  return <SiteFrame>
    <main id="main">
      <section className="platform-top">
        <h1>The optional Sennet platform</h1>
        <div>
          <p>A self-hosted server and web workspace for traces, logs, metrics, agent runs and financial events.</p>
          <p><strong>It is an evaluation build, not production-ready.</strong> You do not need it to find out why a connection failed, and it does not show connection failures yet. For those, <Link to="/docs/installation">install the sennet command</Link>.</p>
          <p className="actions"><Link to="/docs/quickstart" className="act">Try the platform</Link> <Link to="/login">Sign in to a workspace</Link></p>
        </div>
      </section>

      <HeroEvidenceAperture />
      <EvidenceJourney />

      <section className="stage" aria-labelledby="views-title">
        <header>
          <h2 id="views-title">The query stays.<br />The view changes.</h2>
          <p>Move between time series, distributions, pipelines, agent runs, topology, and transmission timelines while preserving scope and selection.</p>
        </header>
        <div className="view-grid">
          <article className="view-card view-card--wide">
            <header><span>Transmission timeline</span><b>Hours to milliseconds</b></header>
            <TransmissionTimeline />
          </article>
          <article className="view-card">
            <header><span>Pipeline</span><b>Stage loss</b></header>
            <div className="mini-tunnel">{pipeline.map(([name, size]) => <i key={name} style={{ width: `${size}%` }}><span>{name}</span><b>{size}k</b></i>)}</div>
          </article>
          <article className="view-card">
            <header><span>Agent run</span><b>Critical path</b></header>
            <svg className="mini-dag" viewBox="0 0 300 130" aria-hidden="true">
              <path d="M30 65h50l45-40h50l45 40h50M80 65l45 40h50l45-40" />
              <circle cx="30" cy="65" r="6" /><circle cx="150" cy="25" r="6" /><circle className="is-retried" cx="150" cy="105" r="6" /><circle cx="220" cy="65" r="6" /><circle className="is-result" cx="270" cy="65" r="6" />
            </svg>
          </article>
        </div>
      </section>

      <section className="stage" id="architecture" aria-labelledby="architecture-title">
        <header>
          <h2 id="architecture-title">Evidence has a route.</h2>
          <p>Each boundary has a different durability and trust contract. Sennet names those boundaries instead of collapsing them into a “live” badge.</p>
        </header>
        <ol className="route">
          {route.map(([name, what, guarantee]) => <li key={name}><h3>{name}</h3><p>{what}</p><p className="route__guarantee">{guarantee}</p></li>)}
        </ol>
      </section>

      <section className="stage" aria-labelledby="boundaries-title">
        <header><h2 id="boundaries-title">Specific by design.<br />Honest by default.</h2></header>
        <div className="table-scroll">
          <table className="capabilities">
            <thead><tr><th scope="col">Domain</th><th scope="col">Current surface</th><th scope="col">Status</th></tr></thead>
            <tbody>{capabilities.map(([domain, surface, status]) => <tr key={domain}><th scope="row">{domain}</th><td>{surface}</td><td className={status.startsWith('Not') ? 'is-missing' : ''}>{status}</td></tr>)}</tbody>
          </table>
        </div>
        <p className="stage__note">Measured local evaluation: 12,000 accepted / durable / stored events with zero lost in the recorded release harness. This is not a production capacity or availability claim.</p>
      </section>

      <section className="stage stage--start" aria-labelledby="start-title">
        <header>
          <h2 id="start-title">From checkout<br />to evidence.</h2>
          <p>Run the local evaluation stack, authenticate, then send explicit fixture or real OTLP data. Demo data is never substituted into a workspace.</p>
          <p><Link to="/docs/quickstart">Read the complete quickstart</Link></p>
        </header>
        <ol className="start">
          <li><strong>Start the control and query service</strong><code>cd backend &amp;&amp; go run .</code></li>
          <li><strong>Start the product workspace</strong><code>cd web &amp;&amp; npm ci &amp;&amp; npm run dev</code></li>
          <li><strong>Send a clearly labelled evaluation fixture</strong><code>python examples/send_fixture.py</code></li>
        </ol>
      </section>
    </main>
  </SiteFrame>;
}
