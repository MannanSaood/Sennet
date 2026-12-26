import type { CSSProperties } from 'react';

const CAUSE = /^ *\[(PROVEN|LIKELY|UNPROVEN)\]/;

/** Output from `sennet why`, exactly as printed, with the line that names the cause picked out. */
export function Verdict({ output, command }: { output: string; command?: string }) {
  const lines = output.split(/(?<=\n)/);
  if (!lines.some(line => CAUSE.test(line))) return output;
  return <>
    {command ? <span className="verdict__command">$ {command}{'\n'}</span> : null}
    {lines.map((line, index) => {
      const indent = { '--indent': line.search(/\S|$/) } as CSSProperties;
      return <span key={index} className="verdict__line" style={indent}>{CAUSE.test(line) ? <b>{line}</b> : line}</span>;
    })}
  </>;
}
