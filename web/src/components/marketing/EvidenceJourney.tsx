import { useEffect, useRef, useState } from 'react';
import { evidenceJourney, DEMO_TRACE_ID, demoLanes } from '@/features/demo/evidenceJourney';

const laneNames = { edge:'Request', agent:'Agents', service:'Services', network:'Network', finance:'Finance' };

/** Clips that run at the same time go on separate rows, with room for their names. */
const lanes = Object.fromEntries(demoLanes.map(lane => {
  const ends: number[] = [];
  const clips = evidenceJourney.flatMap((stage, index) => {
    if (stage.lane !== lane) return [];
    const left = stage.startMs / 4.2;
    const width = Math.max(3, stage.durationMs / 4.2);
    const name = stage.label.length * 1.7 + 4;
    const atEnd = left + name > 100;
    const from = atEnd ? Math.min(left, left + width - name) : left;
    const free = ends.findIndex(end => end <= from);
    const row = free < 0 ? ends.length : free;
    ends[row] = Math.max(left + width, left + (atEnd ? 0 : name));
    return [{ index, row, left, width, atEnd }];
  });
  return [lane, { clips, rows: ends.length }];
}));

export function EvidenceJourney() {
  const [active, setActive] = useState(0);
  const stepRefs = useRef<(HTMLElement | null)[]>([]);
  useEffect(() => {
    const observer = new IntersectionObserver(entries => {
      const visible = entries.filter(entry => entry.isIntersecting).sort((a,b)=>b.intersectionRatio-a.intersectionRatio)[0];
      if (visible) setActive(Number((visible.target as HTMLElement).dataset.step));
    }, { rootMargin:'-36% 0px -42%', threshold:[0,.5,1] });
    stepRefs.current.forEach(step => step && observer.observe(step));
    return () => observer.disconnect();
  }, []);
  const current = evidenceJourney[active];
  return <section className="stage" id="journey" aria-labelledby="journey-title">
    <header>
      <h2 id="journey-title">One request.<br/>Every consequence.</h2>
      <p>The same deterministic trace moves through infrastructure, autonomous decisions, network transit, and a financial lifecycle. This is a labelled product demonstration, not live customer telemetry.</p>
    </header>
    <div className="journey__layout"><div className="journey__viewport" aria-live="polite"><div className="demo-label"><span/> Demo dataset <code>{DEMO_TRACE_ID}</code></div><div className="trace-ruler"><span>0 ms</span><span>100</span><span>200</span><span>300</span><span>392 ms</span></div><div className="trace-stage">
      {demoLanes.map(lane => {
        const { clips, rows } = lanes[lane];
        return <div className="trace-lane" key={lane}><strong>{laneNames[lane]}</strong><div style={{ height: rows * 32 + 14 }}>
          {clips.map(({ index, row, left, width, atEnd }) => {
            const stage = evidenceJourney[index];
            return <button key={stage.id} type="button" className={`trace-clip is-${stage.status}${atEnd ? ' is-end' : ''}${index === active ? ' is-active' : ''}`} style={{ left: `${left}%`, width: `${width}%`, top: row * 32 + 10 }} onClick={() => setActive(index)} aria-label={`${stage.label}, ${stage.durationMs} milliseconds`}>{stage.label}</button>;
          })}
        </div></div>;
      })}
      <div className="trace-playhead" style={{left:`calc(118px + (100% - 118px) * ${Math.min(1,(current.startMs+current.durationMs)/420)})`}} aria-hidden/></div><div className="journey__inspector"><div><span>Focus</span><strong>{current.label}</strong></div><div><span>Source</span><strong>{current.service}</strong></div><div><span>Duration</span><strong>{current.durationMs} ms</strong></div><div><span>Evidence</span><strong>{current.evidence}</strong></div></div></div>
      <div className="journey__steps">{evidenceJourney.map((stage,index)=><article key={stage.id} data-step={index} ref={node=>{stepRefs.current[index]=node}} className={index===active?'is-active':''}><div><h3>{stage.label}</h3><p>{stage.evidence}</p></div></article>)}</div></div>
  </section>;
}
