/** Full, half or empty: how much of the cause was seen. */
export function Certainty({ level }: { level: 'PROVEN' | 'LIKELY' | 'UNPROVEN' }) {
  return <span className="certainty">
    <svg viewBox="0 0 20 20" aria-hidden="true">
      <circle cx="10" cy="10" r="8" />
      {level === 'UNPROVEN' ? null : <path d={level === 'PROVEN' ? 'M10 2a8 8 0 0 1 0 16a8 8 0 0 1 0-16z' : 'M10 2a8 8 0 0 0 0 16z'} />}
    </svg>
    {level}
  </span>;
}
