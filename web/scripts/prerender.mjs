// Turns the client build in dist/ into one HTML file per public page.
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const web = join(dirname(fileURLToPath(import.meta.url)), '..')
const dist = join(web, 'dist')
const { SITE, head, publicPages, render } = await import('../dist-ssr/prerender.js')

const template = await readFile(join(dist, 'index.html'), 'utf8')
const page = (path, body) => {
  const html = template.replace('<!--page-head-->', () => head(path)).replace('<div id="root"></div>', () => `<div id="root">${body}</div>`)
  if (html.includes('<!--page-head-->') || (body && !html.includes(body))) throw new Error('index.html lost its placeholders')
  return html
}
const write = async (file, text) => {
  await mkdir(dirname(join(dist, file)), { recursive: true })
  await writeFile(join(dist, file), text)
}

for (const { path } of publicPages) await write(join(path, 'index.html'), page(path, await render(path)))
await write('404.html', page('/404', await render('/404')))
// The workspace is a normal client-side app: an empty page that its script fills in.
await write('app.html', page('/dashboard', ''))

const urls = publicPages.filter(item => item.index).map(item => `  <url><loc>${SITE}${item.path}</loc></url>`)
await write('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join('\n')}\n</urlset>\n`)
await write('robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${SITE}/sitemap.xml\n`)
await rm(join(web, 'dist-ssr'), { recursive: true })
console.log(`pre-rendered ${publicPages.length} pages`)
process.exit(0)
