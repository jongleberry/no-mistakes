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

declare const items: Page[];
declare const keyName: string;

test('thenable known', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const key = 'then';
  const result = { pending: Promise.all([{ [key]() { act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('thenable unknown', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const key = keyName;
  const result = { pending: Promise.all([{ [key]() { act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('thenable ordinary', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const key = 'open';
  const result = { pending: Promise.all([{ [key]() { act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed field', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const key = 'then';
  const result = { pending: Promise.all([{ [key]: () => act(sessionPage) }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('raw index', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { text: String.raw({ raw: { length: 1, get 0() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('raw length', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { text: String.raw({ raw: { get length() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('raw array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { text: String.raw({ raw: [{ toString: () => act(sessionPage) }] }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('raw element', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { text: String.raw({ raw: { length: 1, 0: { toString: () => act(sessionPage) } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('raw plain', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { text: String.raw({ raw: ['a', 'b'] }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index map', async ({ page }) => {
  items.map((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index filter', async ({ page }) => {
  items.filter((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index some', async ({ page }) => {
  items.some((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index forEach', async ({ page }) => {
  items.forEach((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index find', async ({ page }) => {
  items.find((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index flatMap', async ({ page }) => {
  items.flatMap((_p: Page, i) => i.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index reduce', async ({ page }) => {
  items.reduce((acc, _p: Page, i) => (i.toFixed(0), acc), 0);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('index reduceRight', async ({ page }) => {
  items.reduceRight((acc, _p: Page, i) => (i.toFixed(0), acc), 0);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('comparator element', async ({ page }) => {
  items.sort((_left, right) => (right.toString(), 0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('opaque element', async ({ page }) => {
  items.map((p, _i) => p.toString());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
