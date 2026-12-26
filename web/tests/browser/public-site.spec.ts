import { test, expect, type Page } from '@playwright/test';

const overflow = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
const ladders = ['connection-reset-by-peer', 'idle-connection-dropped-350-seconds', 'connection-refused', 'accept-queue-full', 'large-packets-mtu', 'closed-connection-reused'];

test('public pages take over from their HTML without errors, at every width', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
  page.on('pageerror', error => errors.push(String(error)));
  for (const path of ['/', '/platform', '/docs', '/docs/compare', '/docs/api', ...ladders.map(slug => `/docs/${slug}`)]) {
    await page.goto(path);
    await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
    expect(await overflow(page), path).toBe(0);
  }
  for (const slug of ladders) {
    await page.goto(`/docs/${slug}`);
    await expect(page.locator('.article .ladder')).toBeVisible();
  }
  expect(errors).toEqual([]);
});

test('moving between pages updates the title, canonical and page', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('link', { name: /Connection refused/ }).first().click();
  await expect(page).toHaveURL(/\/docs\/connection-refused$/);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Connection refused');
  await expect(page).toHaveTitle(/^Connection refused/);
  await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href', 'https://sennet.vercel.app/docs/connection-refused');
  await page.getByRole('link', { name: 'Sennet home' }).first().click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Find out who killed your connection');
  await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href', 'https://sennet.vercel.app/');
});

test('the install command and lab output copy exactly', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  // Windows puts its own line endings on the clipboard.
  const clipboard = async () => (await page.evaluate(() => navigator.clipboard.readText())).replaceAll('\r\n', '\n');
  await page.goto('/');
  await page.getByRole('button', { name: 'Copy' }).first().click();
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible();
  expect(await clipboard()).toBe('curl -fsSL https://raw.githubusercontent.com/MannanSaood/Sennet/main/install.sh | sudo sh');
  await page.goto('/docs/connection-reset-by-peer');
  const block = page.locator('.code-block').filter({ hasText: '[PROVEN]' }).first();
  await block.getByRole('button').click();
  await expect(block.getByRole('button')).toContainText('Copied');
  expect(await clipboard()).toMatch(/ -> .*\n {2}\[PROVEN\] .*\n {4}- /);
});

test('the documentation menu can be searched, and opens on a phone', async ({ page }, info) => {
  await page.goto('/docs');
  const menu = page.getByRole('navigation', { name: 'Documentation' });
  if (info.project.name === 'mobile') {
    await expect(menu).toBeHidden();
    await page.getByRole('button', { name: 'All documentation pages' }).click();
  }
  await page.getByLabel('Search documentation').fill('mtu');
  await menu.getByRole('link', { name: 'Large packets disappear' }).click();
  await expect(page).toHaveURL(/large-packets-mtu$/);
});

test('unknown pages return 404, and workspace routes open directly', async ({ page }) => {
  for (const path of ['/nope', '/docs/nope', '/dashboard/nope']) expect((await page.goto(path))?.status(), path).toBe(404);
  await expect(page.getByRole('heading', { name: 'There is no page here' })).toBeVisible();
  await page.route('**/api/session', route => route.fulfill({ status: 401, json: { error: 'unauthenticated' } }));
  for (const path of ['/login', '/register', '/dashboard', '/dashboard/traces', '/dashboard/settings']) {
    const response = await page.goto(path);
    expect(response?.status(), path).toBe(200);
    expect(response?.headers()['x-robots-tag'], path).toContain('noindex');
  }
});

test('the site can be read without JavaScript', async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  await page.goto('http://127.0.0.1:4173/');
  await expect(page.getByRole('heading', { name: 'Find out who killed your connection' })).toBeVisible();
  await page.goto('http://127.0.0.1:4173/docs/idle-connection-dropped-350-seconds');
  await expect(page.getByText('[LIKELY] A device between the two servers dropped the idle connection').first()).toBeVisible();
  await page.close();
});
