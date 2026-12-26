import { useRef, useState, type ReactNode } from 'react';
import { Check, Copy } from 'lucide-react';

export function CodeBlock({ children }: { children?: ReactNode }) {
  const [copied, setCopied] = useState(false);
  const block = useRef<HTMLPreElement>(null);
  const copy = () => {
    // Highlighted code is split into elements, so read the text from the page.
    void navigator.clipboard.writeText((block.current?.textContent ?? '').replace(/\n$/, ''));
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  };
  return <div className="code-block">
    <button type="button" aria-label="Copy code" onClick={copy}>{copied ? <Check /> : <Copy />}{copied ? 'Copied' : 'Copy'}</button>
    <pre ref={block}>{children}</pre>
  </div>;
}
