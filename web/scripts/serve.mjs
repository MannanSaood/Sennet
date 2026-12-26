// Serves dist/ the way vercel.json asks Vercel to, for local previews and browser tests.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { dirname, extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'

const web = join(dirname(fileURLToPath(import.meta.url)), '..')
const dist = join(web, 'dist')
const config = JSON.parse(await readFile(join(web, 'vercel.json'), 'utf8'))
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.xml': 'application/xml', '.txt': 'text/plain; charset=utf-8', '.json': 'application/json' }
const match = (rules, path) => rules.find(rule => new RegExp(`^${rule.source}$`).test(path))
const read = path => readFile(join(dist, normalize(path))).then(body => ({ body, type: types[extname(path)] ?? 'application/octet-stream' }), () => null)

const port = Number(process.argv[2] ?? 4173)
createServer(async (request, response) => {
  const path = decodeURIComponent(new URL(request.url, 'http://localhost').pathname)
  const redirect = path.length > 1 && path.endsWith('/') ? path.replace(/\/+$/, '') || '/' : match(config.redirects, path)?.destination
  if (redirect) return response.writeHead(308, { location: redirect }).end()
  const file = await read(path) ?? await read(join(path, 'index.html')) ?? await read(match(config.rewrites, path)?.destination ?? 'missing')
  const { body, type } = file ?? await read('404.html')
  const extra = Object.fromEntries((match(config.headers, path)?.headers ?? []).map(header => [header.key, header.value]))
  response.writeHead(file ? 200 : 404, { 'content-type': type, ...extra }).end(body)
}).listen(port, '127.0.0.1', () => console.log(`http://127.0.0.1:${port}`))
