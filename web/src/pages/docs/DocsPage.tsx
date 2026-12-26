import { Suspense, use, useEffect, useRef, type ReactNode } from 'react';
import { Link, useParams } from 'react-router-dom';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import rehypeHighlight from 'rehype-highlight';
import rehypeRaw from 'rehype-raw';
import { DocsLayout } from './DocsLayout';
import { docPath, docsNavigation, type DocEntry } from '@/content/docs/navigation';
import { CodeBlock } from '@/components/docs/CodeBlock';
import { ProductVideo } from '@/components/docs/ProductVideo';
import { Ladder } from '@/components/marketing/Ladder';
import { Verdict } from '@/components/marketing/Verdict';
import { SITE } from '@/lib/pages';
import { NotFoundPage } from '@/pages/NotFoundPage';

const modules = import.meta.glob<string>('/src/content/docs/*.md', { query: '?raw', import: 'default' });
const pages = new Map<string, Promise<string>>();

/** The same promise every time, so that pre-rendering and hydration can both wait for it. */
function load(slug: string) {
  let page = pages.get(slug);
  if (!page) {
    page = modules[`/src/content/docs/${slug}.md`]().catch(() => {
      pages.delete(slug);
      return '# Documentation unavailable\n\nThe page could not be loaded. Please reload it.';
    });
    pages.set(slug, page);
  }
  return page;
}

const slugify = (value: string) => value.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/(^-|-$)/g, '');

function textOf(node: ReactNode): string {
  if (typeof node === 'string' || typeof node === 'number') return String(node);
  if (Array.isArray(node)) return node.map(textOf).join('');
  if (node && typeof node === 'object' && 'props' in node) return textOf((node.props as { children?: ReactNode }).children);
  return '';
}

function Markdown({ children }: { children: string }) {
  return <ReactMarkdown
    remarkPlugins={[remarkGfm]}
    rehypePlugins={[rehypeRaw, rehypeHighlight]}
    components={{
      h2: ({ children }) => <h2 id={slugify(textOf(children))}>{children}</h2>,
      pre: ({ children }) => <CodeBlock>{children}</CodeBlock>,
      code: ({ className, children }) => <code className={className}>{typeof children === 'string' ? <Verdict output={children} /> : children}</code>,
      table: ({ children }) => <div className="table-scroll"><table>{children}</table></div>,
      a: ({ href = '', children }) => {
        const here = href.replace(SITE, '');
        return here.startsWith('/') ? <Link to={here}>{children}</Link> : <a href={href}>{children}</a>;
      },
    }}
  >{children}</ReactMarkdown>;
}

const TRANSCRIPT = 'Sennet follows one request through gateway admission, agent handoffs, model and tool calls, application services, network transmission, financial state, and the final result. Every relationship shown must come from trace parents, span links, or explicit domain identifiers.';

function Article({ entry }: { entry: DocEntry }) {
  const content = use(load(entry.slug));
  const article = useRef<HTMLElement>(null);
  const index = docsNavigation.indexOf(entry);
  const previous = docsNavigation[index - 1];
  const next = docsNavigation[index + 1];
  const toc = [...content.matchAll(/^##\s+(.+)$/gm)].map(match => {
    const label = match[1].replace(/[`*_]/g, '');
    return { label, id: slugify(label) };
  });
  useEffect(() => { article.current?.focus({ preventScroll: true }); }, [entry]);

  // The title and the short answer, with the drawing beside them, then the rest.
  const [lead, ...rest] = content.split(/^(?=## )/m);

  return <DocsLayout toc={toc}>
    <article id="top" ref={article} tabIndex={-1} className="article">
      <div className={`article__lead${entry.ladder ? ' has-ladder' : ''}`}>
        <Markdown>{lead}</Markdown>
        {entry.ladder ? <Ladder name={entry.ladder} /> : null}
      </div>
      {entry.video ? <ProductVideo {...entry.video} title={entry.title} transcript={TRANSCRIPT} /> : null}
      <Markdown>{rest.join('')}</Markdown>
      <nav className="article__pager" aria-label="Previous and next pages">
        {previous ? <Link to={docPath(previous.slug)} rel="prev"><small>Previous</small>{previous.title}</Link> : <span />}
        {next ? <Link to={docPath(next.slug)} rel="next"><small>Next</small>{next.title}</Link> : null}
      </nav>
    </article>
  </DocsLayout>;
}

export function DocsPage() {
  const { '*': slug } = useParams();
  const entry = docsNavigation.find(item => item.slug === (slug || 'introduction'));
  if (!entry) return <NotFoundPage />;
  return <Suspense fallback={<DocsLayout />}><Article key={entry.slug} entry={entry} /></Suspense>;
}
