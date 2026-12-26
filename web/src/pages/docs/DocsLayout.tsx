import type { ReactNode } from 'react';
import { SiteFrame } from '@/components/layout/SiteFrame';
import { DocsSidebar } from '@/components/layout/DocsSidebar';

export function DocsLayout({ children, toc = [] }: { children?: ReactNode; toc?: { id: string; label: string }[] }) {
  return <SiteFrame>
    <div className="docs">
      <DocsSidebar />
      <main id="main">{children}</main>
      {toc.length > 1 ? <nav className="docs-toc" aria-label="On this page">
        <h2>On this page</h2>
        {toc.map(item => <a key={item.id} href={`#${item.id}`}>{item.label}</a>)}
      </nav> : null}
    </div>
  </SiteFrame>;
}
