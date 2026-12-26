import { docPath, docsNavigation } from '@/content/docs/navigation';

export const SITE = 'https://sennet.vercel.app';
export const REPOSITORY = 'https://github.com/MannanSaood/Sennet';
export const INSTALL = 'curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh';
export const SOCIAL_IMAGE = `${SITE}/brand/sennet-social.png`;

export type Page = { path: string; title: string; description: string; index: boolean };

/** Every page that is rendered to HTML at build time. The sitemap lists those with `index`. */
export const publicPages: Page[] = [
  {
    path: '/',
    title: 'Find out who killed your connection: TCP resets, refusals and timeouts | Sennet',
    description: 'Connection reset by peer, refused or timed out? Sennet uses eBPF to record how TCP connections end on Linux, then names the cause and shows the evidence.',
    index: true,
  },
  {
    path: '/platform',
    title: 'The optional Sennet platform: self-hosted traces, logs and metrics (evaluation build)',
    description: 'An optional self-hosted server and workspace for traces, logs, metrics, agent runs and financial events. An evaluation build, not production-ready.',
    index: true,
  },
  ...docsNavigation.map(entry => ({
    path: docPath(entry.slug),
    title: `${entry.headTitle ?? entry.title} | Sennet`,
    description: entry.description,
    index: entry.index !== false,
  })),
];

const NOT_FOUND = 'Page not found | Sennet';
const WORKSPACE = 'Sennet workspace';

export const isWorkspace = (path: string) => /^\/(login|register|dashboard)(\/|$)/.test(path);

export type Head = { title: string; description?: string; canonical?: string; index: boolean };

export function headFor(path: string): Head {
  const page = publicPages.find(item => item.path === (path.replace(/\/+$/, '') || '/'));
  if (!page) return { title: isWorkspace(path) ? WORKSPACE : NOT_FOUND, index: false };
  return { title: page.title, description: page.description, canonical: SITE + page.path, index: page.index };
}
