// Reads the build output the way a crawler without JavaScript would, and fails if a public page is empty or mislabelled.
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const web = join(dirname(fileURLToPath(import.meta.url)), '..')
const dist = join(web, 'dist')
const SITE = 'https://sennet.vercel.app'
const problems = []
const expect = (ok, message) => { if (!ok) problems.push(message) }
const read = file => readFileSync(join(dist, file), 'utf8')
const decode = text => text.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#x27;/g, "'").replace(/&amp;/g, '&')
const visible = html => decode(html.replace(/<(script|style|template|svg)\b[\s\S]*?<\/\1>/g, ' ').replace(/<!--[\s\S]*?-->/g, '').replace(/<[^>]+>/g, ' ')).replace(/\s+/g, ' ')
const words = text => text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? []
const attribute = (html, pattern) => { const found = [...html.matchAll(pattern)]; return found.length === 1 ? decode(found[0][1]) : `(${found.length} found)` }

const sitemap = read('sitemap.xml')
expect(sitemap.startsWith('<?xml'), 'sitemap.xml is not XML')
const listed = [...sitemap.matchAll(/<loc>(.*?)<\/loc>/g)].map(match => match[1])
expect(new Set(listed).size === listed.length, 'sitemap.xml lists a page twice')
expect(read('robots.txt').includes(`Sitemap: ${SITE}/sitemap.xml`), 'robots.txt does not name the sitemap')

const sources = readdirSync(join(web, 'src/content/docs')).filter(name => name.endsWith('.md')).map(name => name.slice(0, -3))
const pages = ['/', '/platform', ...sources.map(slug => slug === 'introduction' ? '/docs' : `/docs/${slug}`)]
const config = JSON.parse(readFileSync(join(web, 'vercel.json'), 'utf8'))
const served = path => existsSync(join(dist, path, path === '/' ? 'index.html' : '')) && (path.includes('.') || existsSync(join(dist, path, 'index.html')))
  || config.rewrites.some(rule => new RegExp(`^${rule.source}$`).test(path))

const seen = { title: new Map(), description: new Map() }
for (const path of pages) {
  const file = join(path, 'index.html')
  if (!existsSync(join(dist, file))) { problems.push(`${path}: not pre-rendered`); continue }
  const html = read(file)
  const body = html.slice(html.indexOf('<div id="root">'))
  const text = visible(body)

  expect(!/signal-loader|<template|<div hidden/.test(body), `${path}: still shows a loading state`)
  expect((body.match(/<h1[\s>]/g) ?? []).length === 1, `${path}: needs exactly one h1`)
  if (path.startsWith('/docs')) {
    const source = readFileSync(join(web, 'src/content/docs', `${path.split('/')[2] ?? 'introduction'}.md`), 'utf8').replace(/\{\{lab:([\w.-]+)\}\}/g, (_, name) => readFileSync(join(web, 'src/content/lab', `${name}.txt`), 'utf8'))
    const main = new Set(words(visible(body.slice(body.indexOf('<article')))))
    const missing = words(source.replace(/\]\([^)]*\)/g, ']').replace(/^```\w*$/gm, '').replace(/^\s*\d+\. /gm, '').replace(/<[^>]+>/g, ' ')).filter(word => !main.has(word))
    expect(missing.length === 0, `${path}: text missing from the HTML: ${[...new Set(missing)].slice(0, 8).join(', ')}`)
  } else {
    expect(words(text).length > 250, `${path}: only ${words(text).length} words in the HTML`)
  }

  const canonical = attribute(html, /<link rel="canonical" href="([^"]*)"/g)
  expect(canonical === SITE + path, `${path}: canonical is ${canonical}`)
  expect(attribute(html, /<meta property="og:url" content="([^"]*)"/g) === SITE + path, `${path}: og:url differs`)
  for (const [name, pattern] of [['title', /<title>([^<]*)<\/title>/g], ['description', /<meta name="description" content="([^"]*)"/g]]) {
    const value = attribute(html, pattern)
    expect(value.length > 10, `${path}: ${name} is ${value}`)
    expect(!seen[name].has(value), `${path}: same ${name} as ${seen[name].get(value)}`)
    seen[name].set(value, path)
  }
  const image = attribute(html, /<meta property="og:image" content="([^"]*)"/g)
  const png = image.startsWith(`${SITE}/`) && existsSync(join(dist, image.slice(SITE.length))) ? readFileSync(join(dist, image.slice(SITE.length))) : null
  expect(png?.readUInt32BE(16) === 1200 && png.readUInt32BE(20) === 630, `${path}: social image is not a 1200x630 PNG: ${image}`)

  const hidden = /<meta name="robots" content="noindex"/.test(html)
  expect(hidden !== listed.includes(SITE + path), `${path}: must be either in the sitemap or noindex`)
  for (const [, link] of body.matchAll(/<a [^>]*href="(\/[^"#?]*)/g)) expect(served(link), `${path}: broken link to ${link}`)
}
expect(listed.every(url => pages.includes(url.slice(SITE.length))), 'sitemap.xml lists a page that does not exist')

for (const file of ['app.html', '404.html']) {
  const html = read(file)
  expect(/<meta name="robots" content="noindex"/.test(html), `${file}: needs noindex`)
  expect(!html.includes('rel="canonical"'), `${file}: must not have a canonical`)
}
const home = read('index.html')
for (const line of ['Find out who killed your connection', 'If it cannot prove it, it says so.']) expect(visible(home).includes(line), `home: missing "${line}"`)
const data = JSON.parse(attribute(home, /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g))
expect(data['@type'] === 'SoftwareApplication' && !data.aggregateRating && !data.review, 'home: wrong structured data')

if (problems.length) { console.error(problems.map(problem => `FAIL ${problem}`).join('\n')); process.exit(1) }
console.log(`${pages.length} public pages have their text, title and canonical in the HTML; ${listed.length} are in the sitemap`)
