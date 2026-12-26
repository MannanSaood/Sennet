// Draws public/brand/sennet-social.png, the picture shown when a link is shared, from the top of the home page.
// Run it after a build, when the headline or the drawing changes: node scripts/social-image.mjs
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { chromium } from '@playwright/test'

const server = spawn(process.execPath, ['scripts/serve.mjs', '4174'], { stdio: ['ignore', 'pipe', 'inherit'] })
await once(server.stdout, 'data')
const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL })
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, reducedMotion: 'reduce' })
  await page.goto('http://127.0.0.1:4174/')
  await page.addStyleTag({ content: `
    .bar nav, .hero .install-command, .hero__note, main > :not(.hero), .foot { display: none !important }
    .site { --edge: 64px !important; background: var(--tint) }
    .bar { padding-top: 40px !important }
    .site .hero { height: 526px; padding-block: 0 36px; grid-template-columns: 1.15fr .85fr; gap: 48px }
    .site .hero h1 { font-size: 86px }
    .hero__copy > p { font-size: 23px !important }
    .hero .ladder { max-width: none }` })
  await page.evaluate(() => document.fonts.ready)
  await page.screenshot({ path: 'public/brand/sennet-social.png' })
} finally {
  await browser.close()
  server.kill()
}
