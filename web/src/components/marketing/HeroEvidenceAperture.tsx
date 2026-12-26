import { useState, type CSSProperties } from 'react';
import { DEMO_TRACE_ID, evidenceJourney } from '@/features/demo/evidenceJourney';

const nodePositions: Record<string, { x: number; y: number }> = {
  request: { x: 6, y: 50 },
  gateway: { x: 18, y: 50 },
  supervisor: { x: 31, y: 50 },
  'risk-agent': { x: 44, y: 24 },
  'route-agent': { x: 44, y: 76 },
  model: { x: 58, y: 16 },
  tool: { x: 58, y: 35 },
  payments: { x: 59, y: 69 },
  network: { x: 72, y: 69 },
  risk: { x: 81, y: 50 },
  settlement: { x: 89, y: 69 },
  result: { x: 96, y: 50 },
};

const connections = [
  ['request', 'gateway'], ['gateway', 'supervisor'],
  ['supervisor', 'risk-agent'], ['supervisor', 'route-agent'],
  ['risk-agent', 'model'], ['risk-agent', 'tool'],
  ['route-agent', 'payments'], ['model', 'risk'], ['tool', 'risk'],
  ['payments', 'network'], ['network', 'risk'], ['risk', 'settlement'],
  ['settlement', 'result'],
] as const;

function connectionPath(fromId: string, toId: string) {
  const from = nodePositions[fromId];
  const to = nodePositions[toId];
  const x1 = from.x * 10;
  const y1 = from.y * 5.2;
  const x2 = to.x * 10;
  const y2 = to.y * 5.2;
  const bend = Math.max(24, (x2 - x1) * .42);
  return `M${x1} ${y1} C${x1 + bend} ${y1} ${x2 - bend} ${y2} ${x2} ${y2}`;
}

export function HeroEvidenceAperture() {
  const [selectedId, setSelectedId] = useState('supervisor');
  const selectedIndex = evidenceJourney.findIndex(stage => stage.id === selectedId);
  const selected = evidenceJourney[selectedIndex];

  return <section className="stage" aria-labelledby="aperture-title">
    <header>
      <h2 id="aperture-title">Follow the evidence.</h2>
      <p>Sennet reconstructs what happened across infrastructure, agents, network traffic, and financial workflows, without pretending correlation is causality.</p>
    </header>

    <div className="evidence-aperture" aria-label="Interactive product demonstration following one trace through the system">
      <div className="evidence-aperture__chrome">
        <span><i/> Product demonstration</span>
        <code>{DEMO_TRACE_ID}</code>
        <code>12 observed spans</code>
        <code>392 ms</code>
      </div>
      <div className="evidence-aperture__field">
        <div className="evidence-aperture__depth" aria-hidden><i/><i/><i/><i/></div>
        <svg viewBox="0 0 1000 520" preserveAspectRatio="none" role="img" aria-labelledby="aperture-map-title">
          <title id="aperture-map-title">A deterministic request trace branching through agents, model and tool calls, application services, network transmission, risk checks, and settlement.</title>
          <defs>
            <linearGradient id="route-focus" x1="0" x2="1"><stop style={{ stopColor: 'var(--signal-amber)' }}/><stop offset=".55" style={{ stopColor: 'var(--signal-lime)' }}/><stop offset="1" style={{ stopColor: 'var(--signal-blue)' }}/></linearGradient>
          </defs>
          <g className="evidence-aperture__routes">
            {connections.map(([from, to]) => <path key={`${from}-${to}`} d={connectionPath(from, to)} className={selectedId === from || selectedId === to ? 'is-related' : undefined}/>) }
          </g>
          <path className="evidence-aperture__spine" d="M60 260 C180 260 210 260 310 260 C430 260 450 359 590 359 C720 359 745 260 810 260 C870 260 905 359 960 260"/>
        </svg>
        <div className="evidence-aperture__nodes">
          {evidenceJourney.map((stage, index) => {
            const position = nodePositions[stage.id];
            return <button
              key={stage.id}
              type="button"
              className={`aperture-node is-${stage.status}${stage.id === selectedId ? ' is-selected' : ''}`}
              style={{ left:`${position.x}%`, top:`${position.y}%`, '--node-order': index } as CSSProperties}
              onClick={() => setSelectedId(stage.id)}
              aria-pressed={stage.id === selectedId}
              aria-label={`${stage.label}: ${stage.evidence}`}
            ><i/><span>{stage.label}</span><small>{stage.durationMs} ms</small></button>;
          })}
        </div>
        <div className="evidence-aperture__scan" style={{ left:`${nodePositions[selectedId].x}%` }} aria-hidden/>
      </div>
      <div className="evidence-aperture__inspector" aria-live="polite">
        <div className="aperture-index"><span>{String(selectedIndex + 1).padStart(2, '0')}</span><small>/ {evidenceJourney.length}</small></div>
        <div><span>Focus</span><strong>{selected.label}</strong><small>{selected.service}</small></div>
        <div><span>Observed evidence</span><strong>{selected.evidence}</strong></div>
        <div><span>Event window</span><strong>{selected.startMs}—{selected.startMs + selected.durationMs} ms</strong><small className={`status-${selected.status}`}>{selected.status}</small></div>
      </div>
    </div>
  </section>;
}
