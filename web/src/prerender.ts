import { StrictMode, createElement } from 'react'
import { prerender } from 'react-dom/static'
import { StaticRouter } from 'react-router-dom'
import App from './App'
import { REPOSITORY, SITE, SOCIAL_IMAGE, headFor, publicPages } from './lib/pages'

export { SITE, publicPages }

const escape = (value: string) => value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

const software = {
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'Sennet',
  description: 'Records how TCP connections end, inside the Linux kernel, and names who ended them, with the evidence.',
  url: `${SITE}/`,
  image: SOCIAL_IMAGE,
  applicationCategory: 'DeveloperApplication',
  operatingSystem: 'Linux 5.8 or newer, x86-64 or ARM64',
  downloadUrl: `${REPOSITORY}/releases/latest`,
  installUrl: `${SITE}/docs/installation`,
  license: 'https://www.apache.org/licenses/LICENSE-2.0',
  isAccessibleForFree: true,
  offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
  sameAs: REPOSITORY,
}

export function head(path: string) {
  const page = headFor(path)
  const meta = (key: string, name: string, value: string) => `<meta ${key}="${name}" content="${escape(value)}" />`
  return [
    `<title>${escape(page.title)}</title>`,
    page.description && meta('name', 'description', page.description),
    page.canonical && `<link rel="canonical" href="${page.canonical}" />`,
    !page.index && meta('name', 'robots', 'noindex'),
    page.canonical && meta('property', 'og:url', page.canonical),
    meta('property', 'og:type', 'website'),
    meta('property', 'og:site_name', 'Sennet'),
    meta('property', 'og:title', page.title),
    page.description && meta('property', 'og:description', page.description),
    meta('property', 'og:image', SOCIAL_IMAGE),
    meta('property', 'og:image:width', '1200'),
    meta('property', 'og:image:height', '630'),
    meta('property', 'og:image:alt', 'Sennet: find out who killed your connection'),
    meta('name', 'twitter:card', 'summary_large_image'),
    path === '/' && `<script type="application/ld+json">${JSON.stringify(software).replace(/</g, '\\u003c')}</script>`,
  ].filter(Boolean).join('\n    ')
}

export async function render(path: string) {
  const app = createElement(StrictMode, null, createElement(StaticRouter, { location: path }, createElement(App)))
  const { prelude } = await prerender(app, {
    // Keep large pages in place; by default React hides them until a script moves them in.
    progressiveChunkSize: Infinity,
    onError(error) { throw error },
  })
  return new Response(prelude).text()
}
