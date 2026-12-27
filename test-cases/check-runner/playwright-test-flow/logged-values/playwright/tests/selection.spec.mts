import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('inherited number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ __proto__: { valueOf: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: String({ __proto__: { toString() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited unary', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: +{ __proto__: { valueOf: () => act(sessionPage) } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited json', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ __proto__: { toJSON: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ __proto__: { open: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertyNames', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyNames({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertySymbols', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertySymbols({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertyDescriptors', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyDescriptors({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isFrozen', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isFrozen({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isSealed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isSealed({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isExtensible', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isExtensible({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection keys', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.keys({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getPrototypeOf', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getPrototypeOf({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection eager', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyNames({ code: act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('field read', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('field reload', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed read', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } })['tools'].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed reload', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } })['tools'].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array read', async ({ page }) => {
  const result = { n: [{ read: () => 1, reload: (p: Page) => p.reload() }][0].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array reload', async ({ page }) => {
  const result = { n: [{ read: () => 1, reload: (p: Page) => p.reload() }][0].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('mixed read', async ({ page }) => {
  const result = { n: ({ tools: [{ read: () => 1, reload: (p: Page) => p.reload() }] }).tools[0].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('mixed reload', async ({ page }) => {
  const result = { n: ({ tools: [{ read: () => 1, reload: (p: Page) => p.reload() }] }).tools[0].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread read', async ({ page }) => {
  const result = { n: ({ ...{ tools: { read: () => 1, reload: (p: Page) => p.reload() } } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread reload', async ({ page }) => {
  const result = { n: ({ ...{ tools: { read: () => 1, reload: (p: Page) => p.reload() } } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class read', async ({ page }) => {
  const result = { n: (class { static tools = { read: () => 1, reload: (p: Page) => p.reload() } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class reload', async ({ page }) => {
  const result = { n: (class { static tools = { read: () => 1, reload: (p: Page) => p.reload() } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

import { inspect } from 'node:util';
class Garden {
  constructor(readonly page: Page) {}
  toString() { return this.page.getByRole('button').click(); }
}
declare const gardens: Set<Garden>;
declare const keyed: Map<Garden, string>;

test('factory member', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (() => ({ run: act }))().run(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('factory computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (() => ({ run: act }))()['run'](sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('factory nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (() => ({ tools: { run: act } }))().tools.run(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('factory stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (() => ({ run: act }))().run };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shallow values', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.values([{ get value() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shallow entries', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.entries([{ get value() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shallow assign', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({}, [{ get value() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getOwnPropertyDescriptor target', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyDescriptor({ toString() { act(sessionPage); return 'x'; } }, 'x') };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getOwnPropertyDescriptor key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyDescriptor({}, { toString() { act(sessionPage); return 'x'; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('hasOwn target', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.hasOwn({ toString() { act(sessionPage); return 'x'; } }, 'x') };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('hasOwn key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.hasOwn({}, { toString() { act(sessionPage); return 'x'; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dir default', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.dir({ [inspect.custom]() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dir disabled', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.dir({ [inspect.custom]() { return act(sessionPage); } }, { customInspect: false });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dir enabled', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.dir({ [inspect.custom]() { return act(sessionPage); } }, { customInspect: true });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forEach gardens', async ({ page }) => {
  gardens.forEach((_value, garden) => garden.toString());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forEach keyed', async ({ page }) => {
  keyed.forEach((_value, garden) => garden.toString());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array forEach', async ({ page }) => {
  const labels = ['x']; labels.forEach((_value, index) => index.toFixed(0));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry first', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ get 0() { return act(sessionPage); }, 1: 1 }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry second', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ 0: 'x', get 1() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ 0: { toString: () => act(sessionPage) }, 1: 1 }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ 0: 'x', 1: 1, get 2() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return json method', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return { get value() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return json arrow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON: () => ({ get value() { return act(sessionPage); } }) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return json nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return [{ get value() { return act(sessionPage); } }]; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('return json plain', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return { value: 1 }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('loop sync', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  for (const value of { *[Symbol.iterator]() { act(sessionPage); yield 1; } }) {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('loop async', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  for await (const value of { async *[Symbol.asyncIterator]() { act(sessionPage); yield 1; } }) {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('loop bound', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const values = { *[Symbol.iterator]() { act(sessionPage); yield 1; } }; for (const value of values) {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('loop stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  for (const value of [act]) {}
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
