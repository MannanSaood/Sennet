import { useState } from 'react';
import { INSTALL } from '@/lib/pages';

export function InstallCommand() {
  const [copied, setCopied] = useState(false);
  const copy = () => void navigator.clipboard?.writeText(INSTALL).then(() => setCopied(true));
  return <div className="install-command">
    <code tabIndex={0} aria-label="Install command">{INSTALL}</code>
    <button type="button" onClick={copy}><span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span></button>
  </div>;
}
