import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const title: string;
declare function run(callback: (page: Page) => unknown): unknown;

test('eager arrow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify({ toJSON: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager method', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify({ toJSON() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify([{ field: { toJSON: () => act(sessionPage) } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify({ get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager freeze', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify(Object.freeze({ toJSON: () => act(sessionPage) })) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: Number({ valueOf: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: String({ toString() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager copy', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: Object.values({ get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound serialization', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const data = { toJSON: () => act(sessionPage) };
  const result = [JSON.stringify(data)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition serialization', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  if (JSON.stringify({ toJSON: () => act(sessionPage) })) console.log(title);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('ordinary serialization', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify({ title }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('serialize unrelated function', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify({ act }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('throw constructor', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  try { throw new Error('operation: ' + act(sessionPage)); } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('throw binary', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  try { throw 'failed: ' + act(sessionPage); } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('throw choice', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  try { throw title ? act(sessionPage) : 'ok'; } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('throw optional', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  try { throw act?.(sessionPage); } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('throw sequence', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  try { throw (title, act(sessionPage)); } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('ordinary throw', async ({ page }) => {
  try { throw new Error('operation: ' + title); } catch {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored field', async ({ page }) => {
  console.log({ open: (p: Page) => p.reload() });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored array', async ({ page }) => {
  console.log([function (p: Page) { return p.reload(); }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored captured', async ({ page }) => {
  console.log({ open: () => page.reload() });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored direct', async ({ page }) => {
  console.log((p: Page) => p.reload());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored nested', async ({ page }) => {
  console.log([{ open: async (p: Page) => { await p.reload(); } }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log stored spread', async ({ page }) => {
  console.log({ ...{ open: (p: Page) => p.reload() } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log invoked inline', async ({ page }) => {
  console.log({ open: ((p: Page) => p.reload())(sessionPage) });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log invoked helper', async ({ page }) => {
  console.log([run((p: Page) => p.reload())]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('values reads a method without invoking it', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: Object.values({ toString: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('identity does not coerce its operands', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: Object.is({ valueOf: () => act(sessionPage) }, title) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('serializing a boolean leaves the original object alone', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: JSON.stringify(Boolean({ toJSON: () => act(sessionPage) })) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sealing an object preserves its methods', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 'failed'; };
  const result = { data: Object.seal({ toString: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
