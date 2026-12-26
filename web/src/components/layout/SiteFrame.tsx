import type { ReactNode } from 'react';
import { Link, NavLink } from 'react-router-dom';
import { SennetLogo } from '@/components/brand/SennetLogo';
import { REPOSITORY } from '@/lib/pages';

/** Every public page. site.css applies inside it and nowhere else. */
export function SiteFrame({ children }: { children: ReactNode }) {
  return <div className="site">
    <a className="skip" href="#main">Skip to the page</a>
    <header className="bar">
      <SennetLogo />
      <nav aria-label="Primary">
        <NavLink to="/docs" className={({ isActive }) => isActive ? 'is-here' : ''}>Docs</NavLink>
        <NavLink to="/platform" className={({ isActive }) => isActive ? 'is-here' : ''}>Platform</NavLink>
        <a href={REPOSITORY}>GitHub</a>
        <Link to="/docs/installation" className="act">Install</Link>
      </nav>
    </header>
    {children}
    <footer className="foot">
      <div>
        <SennetLogo />
        <p>Find out who killed your connection.<br />Free and open source, Apache-2.0.</p>
      </div>
      <nav aria-label="Footer">
        <Link to="/docs">Documentation</Link>
        <Link to="/docs/connection-failures">Connection failures guide</Link>
        <Link to="/docs/compare">Compared with other tools</Link>
        <Link to="/platform">Optional platform</Link>
        <Link to="/login">Sign in to a workspace</Link>
        <a href={REPOSITORY}>Source code</a>
      </nav>
    </footer>
  </div>;
}
