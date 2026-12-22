import { useState } from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight, Copy } from 'lucide-react';

const INSTALL = 'curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh';

export function VerdictHero() {
  const [copied, setCopied] = useState(false);
  const copy = () => void navigator.clipboard?.writeText(INSTALL).then(() => setCopied(true));
  return (
    <section className="verdict-hero" aria-labelledby="verdict-title">
      <div className="verdict-hero__copy">
        <h1 id="verdict-title">Find out who killed your connection</h1>
        <p>
          Sennet records how TCP connections end, inside the Linux kernel, and tells you the cause, the
          evidence and the fix. If it cannot prove it, it says so.
        </p>
        <div className="verdict-hero__install">
          <code tabIndex={0} aria-label="Install command">{INSTALL}</code>
          <button type="button" onClick={copy}><Copy aria-hidden="true" /> <span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span></button>
        </div>
        <Link to="/docs/connection-failures" className="text-link">Read the guide <ArrowRight aria-hidden="true" /></Link>
      </div>
      <figure>
        <figcaption>Output for the example recordings in the repository</figcaption>
        <pre>
          {'orders-api  10.0.1.15:48210 -> 10.0.2.40:5432\n'}
          <b>[LIKELY] A device between the two servers dropped the idle connection</b>
          {'\n- this host received a reset\n- \'payments-db\' recorded the whole connection and never sent a reset\n- the connection was silent for 352s, past the 350s AWS NAT/NLB and 240s Azure Load Balancer defaults\n\nNext: Set TCP keepalive, or the client pool\'s idle limit, below the shortest idle timeout on the path.'}
        </pre>
      </figure>
    </section>
  );
}
