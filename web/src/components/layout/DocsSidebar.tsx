import { useMemo, useState } from 'react';
import { NavLink } from 'react-router-dom';
import { docPath, docsNavigation } from '@/content/docs/navigation';

export function DocsSidebar() {
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState(false);
  const sections = useMemo(() => {
    const wanted = query.trim().toLowerCase();
    const found = docsNavigation.filter(item => `${item.title} ${item.summary} ${item.description}`.toLowerCase().includes(wanted));
    return [...new Set(found.map(item => item.section))].map(section => ({ section, items: found.filter(item => item.section === section) }));
  }, [query]);

  return <aside className={`docs-side${open ? ' is-open' : ''}`}>
    <button type="button" className="docs-side__toggle" aria-expanded={open} aria-controls="docs-menu" onClick={() => setOpen(value => !value)}>All documentation pages</button>
    <div id="docs-menu">
      <input type="search" value={query} onChange={event => setQuery(event.target.value)} placeholder="Search page names" aria-label="Search documentation" />
      <nav aria-label="Documentation">
        {sections.map(({ section, items }) => <section key={section}>
          <h2>{section}</h2>
          {items.map(item => <NavLink key={item.slug} end to={docPath(item.slug)}>{item.title}</NavLink>)}
        </section>)}
        {sections.length ? null : <p>No page matches “{query}”.</p>}
      </nav>
    </div>
  </aside>;
}
