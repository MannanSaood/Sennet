import type { CSSProperties, ReactNode } from 'react';

/*
 * TCP drawn the way engineers draw it: one line per machine, time running down.
 * Where the red arrow starts is who ended the connection.
 */
type Place = 'client' | 'path' | 'server';
type Step =
  | { silence: string }
  | {
      from: Place;
      to: Place;
      label: string;
      /** The packet that ended the connection. */
      kill?: boolean;
      /** Nobody knows yet which side of the path this came from. */
      doubt?: boolean;
      /** It never arrived. */
      lost?: boolean;
      heavy?: boolean;
    };
type Drawing = { describe: string; path?: string; steps: Step[]; client?: string; server?: string };

const DRAWINGS = {
  hero: {
    describe: 'A client and a server exchange a request and a reply. After 352 seconds of silence the client sends another request. It stops between the two servers, and a reset comes back from there. The server never sent one.',
    path: 'something in between',
    steps: [
      { from: 'client', to: 'server', label: 'SYN' },
      { from: 'server', to: 'client', label: 'SYN-ACK' },
      { from: 'client', to: 'server', label: 'request' },
      { from: 'server', to: 'client', label: 'reply' },
      { silence: '352 s of silence' },
      { from: 'client', to: 'path', label: 'request' },
      { from: 'path', to: 'client', label: 'RST', kill: true },
    ],
    client: 'reset by peer',
    server: 'never sent it',
  },
  reset: {
    describe: 'The client receives a reset. It may come from the server or from something on the path.',
    steps: [
      { from: 'client', to: 'server', label: 'request' },
      { from: 'server', to: 'client', label: 'RST, but from where?', kill: true, doubt: true },
    ],
  },
  idle: {
    describe: 'After 350 seconds of silence, the next request stops on the path and a reset comes back from there.',
    steps: [
      { from: 'client', to: 'server', label: 'request' },
      { silence: '350 s of silence' },
      { from: 'client', to: 'path', label: 'request' },
      { from: 'path', to: 'client', label: 'RST', kill: true },
    ],
  },
  refused: {
    describe: 'The client asks to connect and the server answers at once with a reset.',
    steps: [
      { from: 'client', to: 'server', label: 'SYN' },
      { from: 'server', to: 'client', label: 'RST', kill: true },
    ],
  },
  queue: {
    describe: 'The client asks to connect three times. Each attempt reaches the server and is dropped there.',
    steps: [
      { from: 'client', to: 'server', label: 'SYN', lost: true },
      { from: 'client', to: 'server', label: 'SYN again', lost: true },
      { from: 'client', to: 'server', label: 'and again', lost: true },
    ],
  },
  mtu: {
    describe: 'A small packet reaches the server and is answered. Large packets disappear on the path.',
    steps: [
      { from: 'client', to: 'server', label: 'small' },
      { from: 'server', to: 'client', label: 'reply' },
      { from: 'client', to: 'path', label: 'large', lost: true, heavy: true },
      { from: 'client', to: 'path', label: 'large', lost: true, heavy: true },
    ],
  },
  reuse: {
    describe: 'The server closes the connection. The client sends a request on it anyway and gets a reset from the server.',
    steps: [
      { from: 'server', to: 'client', label: 'close (FIN)' },
      { from: 'client', to: 'server', label: 'next request' },
      { from: 'server', to: 'client', label: 'RST', kill: true },
    ],
  },
  missing: {
    describe: 'The client asks for this page and the server answers 404.',
    steps: [
      { from: 'client', to: 'server', label: 'GET this page' },
      { from: 'server', to: 'client', label: '404' },
    ],
  },
} satisfies Record<string, Drawing>;

export type LadderName = keyof typeof DRAWINGS;

const X: Record<Place, number> = { client: 34, path: 180, server: 326 };
const TOP = 34;
const STEP = 34;
const SILENCE = 74;
const FALL = 9;

/** `full` runs the lines to the same depth in every drawing, for a row of them. */
export function Ladder({ name, className = '', full = false }: { name: LadderName; className?: string; full?: boolean }) {
  const drawing: Drawing = DRAWINGS[name];
  const shapes: ReactNode[] = [];
  const quiet: [number, number][] = [];
  let y = TOP + 16;

  drawing.steps.forEach((step, index) => {
    const order = { '--order': index } as CSSProperties;
    if ('silence' in step) {
      quiet.push([y - 2, y + SILENCE - 14]);
      shapes.push(<text key={index} className="ladder__silence" style={order} x={X.path} y={y + SILENCE / 2 - 4}>{step.silence}</text>);
      y += SILENCE;
      return;
    }
    const left = X[step.from] < X[step.to];
    const x1 = X[step.from];
    const x2 = X[step.to] + (step.lost ? (left ? -9 : 9) : 0);
    const bottom = y + FALL;
    const kind = step.kill ? ' is-kill' : step.heavy ? ' is-heavy' : '';
    const head = left ? -1 : 1;
    const middle = y + FALL / 2;
    shapes.push(<g key={index} className={`ladder__step${kind}`} style={order}>
      {step.doubt
        ? <><line className="ladder__doubt" x1={x1} y1={y} x2={X.path} y2={middle} /><line pathLength={1} className="ladder__arrow" x1={X.path} y1={middle} x2={x2} y2={bottom} /></>
        : <line pathLength={1} className="ladder__arrow" x1={x1} y1={y} x2={x2} y2={bottom} />}
      {step.lost
        ? <path className="ladder__lost" d={`M${X[step.to] - 6} ${bottom - 6}l12 12m0-12l-12 12`} />
        : <path className="ladder__head" d={`M${x2} ${bottom}l${head * 11} ${-5.5}v10z`} />}
      {step.kill && !step.doubt ? <circle className="ladder__origin" cx={x1} cy={y} r="6.5" /> : null}
      <text x={(step.doubt ? X.client + X.server : x1 + X[step.to]) / 2} y={middle - 7}>{step.label}</text>
    </g>);
    y += STEP;
  });

  const end = Math.max(y - 6, full ? 222 : 0);
  const foot = drawing.client || drawing.server;
  const lifeline = (place: Place) => {
    const stops = [TOP, ...quiet.flat(), end];
    return stops.slice(1).map((stop, index) => <line key={`${place}${index}`} className={`ladder__line${index % 2 ? ' is-quiet' : ''}${place === 'path' ? ' is-path' : ''}`} x1={X[place]} y1={stops[index]} x2={X[place]} y2={stop} />);
  };

  return <svg className={`ladder ${className}`} viewBox={`0 0 360 ${end + (foot ? 26 : full ? 0 : 4)}`} role="img" aria-label={drawing.describe}>
    {lifeline('path')}{lifeline('client')}{lifeline('server')}
    <text className="ladder__name is-start" x="2" y="18">client</text>
    {drawing.path ? <text className="ladder__name is-faint" x={X.path} y="18">{drawing.path}</text> : null}
    <text className="ladder__name is-end" x="358" y="18">server</text>
    {shapes}
    {drawing.client ? <text className="ladder__foot is-start" x="2" y={end + 20}>{drawing.client}</text> : null}
    {drawing.server ? <text className="ladder__foot is-end" x="358" y={end + 20}>{drawing.server}</text> : null}
  </svg>;
}
