import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

class CookieBanner {
  constructor(readonly page: Page) {}

  async accept() {
    await this.page.getByRole('button', { name: 'Accept' }).click();
  }

  async dismiss() {
    await this.page.getByRole('button', { name: 'Dismiss' }).click();
  }

  async status() {
    await this.page.goto('/consent');
    return 'closed';
  }
}

declare const sessionPage: Page;

test('map', async ({ page }) => {
  const accept = (p: Page) => [p].map(item => new CookieBanner(item))[0].accept();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('flatMap', async ({ page }) => {
  const accept = (p: Page) => [p].flatMap(item => [new CookieBanner(item)])[0].dismiss();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('block mapper', async ({ page }) => {
  const accept = (p: Page) => [p].map(function (item) { const banner = new CookieBanner(item); return banner; })[0].status();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduce', async ({ page }) => {
  const accept = (p: Page) => [p].reduce((_old, item) => new CookieBanner(item), undefined as CookieBanner | undefined)!.accept();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduceRight', async ({ page }) => {
  const accept = (p: Page) => [p].reduceRight((_old, item) => new CookieBanner(item), undefined as CookieBanner | undefined)!.dismiss();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored map', async ({ page }) => {
  const accept = (p: Page) => { const banners = [p].map(item => new CookieBanner(item)); return banners[0].accept(); };
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('value mapper', async ({ page }) => {
  const accept = (p: Page) => [p].map(item => item.url())[0].trim();
  const pending = accept(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested if', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if (Boolean(act(sessionPage))) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('optional', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if (act?.(sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('call', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if (act.call(null, sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('while', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  while (act(sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('do while', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  do { console.log('started'); } while (act(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('for', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  for (; act(sessionPage);) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('switch', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  switch (Boolean(act(sessionPage))) { case true: break; }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('case', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  switch (true) { case Boolean(act(sessionPage)): break; }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reference', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if (Boolean(act)) { console.log('available'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('formatter', async ({ page }) => {
  const format = (text: string) => text.trim();
  if (Boolean(format(' ready '))) { console.log('ready'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition invokes a collection callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if ([sessionPage].some(act)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition calls a stored callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const actions = [act];
  if (actions[0](sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('identity mapper does not prove an externally supplied response', async ({ page }) => {
  const status = (response: { status(): number }) => [response].map(item => item)[0].status();
  const result = status(sessionResponse);
  await result;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
declare const sessionResponse: { status(): number };

declare const enabled: boolean;
declare function visit(p: Page): Promise<void>;

test('condition selects a callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const skip = () => false;
  if ((enabled ? act : skip)(sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition calls a callback that forwards its parameter', async ({ page }) => {
  const act = (p: Page) => visit(p);
  if (Boolean(act(sessionPage))) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition invokes a fallback callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const otherAction = () => false;
  if (((enabled && otherAction) || act)(sessionPage)) { console.log('started'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager object field', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: act(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager array element', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [Boolean(act(sessionPage)) && true];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager template substitution', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = `started: ${act(sessionPage)}`;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('storing a deferred call does not invoke it', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { start: () => act(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
