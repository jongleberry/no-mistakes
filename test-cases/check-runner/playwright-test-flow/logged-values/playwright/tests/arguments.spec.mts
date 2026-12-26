import type { Page, Response, Request, Dialog } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare function invoke(callback: (page: Page) => unknown): unknown;
declare function dispatch(callback: (banner: Banner) => unknown): Promise<void>;
declare class Batch { constructor(callback: (page: Page) => unknown); }

class Banner {
  constructor(readonly page: Page) {}
  accept() { return this.page.getByRole('button').click(); }
  dismiss() { return this.page.getByRole('button').click(); }
  status() { return this.page.goto('/garden'); }
  ok() { return this.page.reload(); }
  method() { return this.page.goto('/orchard'); }
}

test('external accept', async ({ page }) => {
  const act = (banner: Banner) => banner.accept();
  await act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('external dismiss', async ({ page }) => {
  const act = (banner: Banner) => banner.dismiss();
  await act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('external status', async ({ page }) => {
  const act = (banner: Banner) => banner.status();
  await act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('external ok', async ({ page }) => {
  const act = (banner: Banner) => banner.ok();
  await act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('external method', async ({ page }) => {
  const act = (banner: Banner) => banner.method();
  await act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unawaited', async ({ page }) => {
  const act = (banner: Banner) => banner.accept();
  act(new Banner(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('via helper', async ({ page }) => {
  const act = (banner: Banner) => banner.accept();
  await dispatch(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('through condition', async ({ page }) => {
  const act = (banner: Banner) => banner.accept();
  if (act(new Banner(sessionPage))) { console.log('called'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('as callback argument', async ({ page }) => {
  const act = (banner: Banner) => banner.accept();
  const result = { started: dispatch(act) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('field argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: invoke(act) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [invoke(act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('template argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = `started ${invoke(act)}`;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('branch argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  if (invoke(act)) { console.log('called'); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('constructor argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [new Batch(act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [invoke(...[act] as const)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: invoke((p) => act(p)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [invoke(p => p.reload())];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { act };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [Boolean(act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('logged argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [console.log(act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('response', async ({ page }) => {
  const ok = (r: Response) => r.ok();
  await page.waitForResponse(ok);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('request', async ({ page }) => {
  const post = (r: Request) => r.method() === 'POST';
  await page.waitForRequest(post);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dialog', async ({ page }) => {
  const close = (dialog: Dialog) => dialog.dismiss();
  page.on('dialog', close);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('response listener', async ({ page }) => {
  page.once('response', (response) => console.log(response.status()));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('formatter', async ({ page }) => {
  const format = (text: string) => text.trim();
  const result = [invokeText(format)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function invokeText(fn: (value: string) => string): unknown;

test('identity mapper of a known response', async ({ page }) => {
  await page.waitForResponse(response => [response].map(item => item)[0].status() === 200);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

class Checkout {
  constructor(readonly page: Page) {}
  continue() { return this.page.goto('/receipt'); }
}

test('external continue', async ({ page }) => {
  const next = (checkout: Checkout) => checkout.continue();
  await next(new Checkout(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('route handler', async ({ page }) => {
  await page.route('**/catalog', route => route.continue());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
