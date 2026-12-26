import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
import { inspect } from 'node:util';

test('from index', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Array.from({ length: 1, get 0() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('from length', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Array.from({ get length() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('from coerce', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Array.from({ length: { valueOf: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('from stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Array.from({ length: 1, 0: act }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward freeze', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([Object.freeze({ then() { act(sessionPage); } })]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward assign', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([Object.assign({}, { then() { act(sessionPage); } })]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward seal', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([Object.seal({ then() { act(sessionPage); } })]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all(Object.freeze([{ then() { act(sessionPage); } }])) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward of', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all(Array.of({ then() { act(sessionPage); } })) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forward stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([Object.freeze({ open: act })]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection direct', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log({ [inspect.custom]() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log([{ data: { [inspect.custom]: () => act(sessionPage) } }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection symbol', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log({ [Symbol.for('nodejs.util.inspect.custom')]() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection plain', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log({ open() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return arrow', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const saved = (() => act)();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return function', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const saved = (function () { return act; })();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return block', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const saved = (() => { return act; })();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return later', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const saved = (() => act)(); saved(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return invoked', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const saved = (() => act(sessionPage))();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
