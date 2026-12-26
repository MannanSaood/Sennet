import { useEffect } from 'react';
import { useLocation } from 'react-router-dom';
import { headFor } from './pages';

function set(selector: string, create: () => HTMLElement, attribute: string, value?: string) {
  let element = document.head.querySelector<HTMLElement>(selector);
  if (value === undefined) return element?.remove();
  if (!element) document.head.append(element = create());
  element.setAttribute(attribute, value);
}

const meta = (key: 'name' | 'property', name: string, value?: string) => set(`meta[${key}="${name}"]`, () => {
  const element = document.createElement('meta');
  element.setAttribute(key, name);
  return element;
}, 'content', value);

/** Pre-rendered pages arrive with the right tags; this keeps them right as people move around. */
export function usePageHead() {
  const { pathname } = useLocation();
  useEffect(() => {
    const head = headFor(pathname);
    document.title = head.title;
    meta('name', 'description', head.description);
    meta('name', 'robots', head.index ? undefined : 'noindex');
    meta('property', 'og:title', head.title);
    meta('property', 'og:description', head.description);
    meta('property', 'og:url', head.canonical);
    set('link[rel="canonical"]', () => Object.assign(document.createElement('link'), { rel: 'canonical' }), 'href', head.canonical);
  }, [pathname]);
}
