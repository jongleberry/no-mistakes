import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { inspect } from 'node:util';
declare const sessionPage: Page;
declare const items: Page[];

test('advance from', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance all', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Promise.all({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: [...{ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance entries', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance arrow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]: () => ({ next: () => { act(sessionPage); return { done: true }; } }) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inert method', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { done: true }; }, unused: act }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry return 0', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ get 0() { return { toString() { return act(sessionPage); } }; } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry return 1', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ get 1() { return { toString() { return act(sessionPage); } }; } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write field', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ([{ set started(value: number) { act(sessionPage); } }][0].started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write class', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ((class { static nested = { set started(value: number) { act(sessionPage); } } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } })['nested'].started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ get nested() { return { set started(value: number) { act(sessionPage); } }; } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } }).nested.other = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array value', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number([[{ valueOf() { return act(sessionPage); }, toString() { return '1'; } }]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number([[{ toString() { return act(sessionPage); }, valueOf() { return '1'; } }]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('prototype inherited', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ __proto__: { set started(value: number) { act(sessionPage); } } }).started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('prototype own', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ __proto__: { set started(value: number) { act(sessionPage); } }, started: 0 }).started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('prototype getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ __proto__: { set started(value: number) { act(sessionPage); } }, get started() { return 1; } }).started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fallback iterable', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ *[Symbol.iterator]() { yield 1; }, get length() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fallback unused', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ length: 1, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fallback outside', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ length: 1, get 1() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fallback index', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ length: 1, get 0() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fallback length', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ get length() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assertion true', async ({ page }) => {
  console.assert(true, { [inspect.custom]() { return 'shown'; } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assertion false', async ({ page }) => {
  console.assert(false, { [inspect.custom]() { return 'shown'; } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assertion 1', async ({ page }) => {
  console.assert(1, { [inspect.custom]() { return 'shown'; } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assertion ok', async ({ page }) => {
  console.assert('ok', { [inspect.custom]() { return 'shown'; } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assert eager', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.assert(true, act(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own values', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.values({ __proto__: { get unused() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own entries', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.entries({ __proto__: { get unused() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own assign', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({}, { __proto__: { get unused() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: { ...{ __proto__: { get unused() { return act(sessionPage); } }, x: 1 } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own json', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ __proto__: { get unused() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own clone', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: structuredClone({ __proto__: { get unused() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: String({ valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number([{ valueOf() { return act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default numeric', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: { [{ valueOf() { return act(sessionPage); } }]: 1 } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('yield delegate', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from((function* () { yield* { *[Symbol.iterator]() { act(sessionPage); yield 1; } }; })()) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('yield suspended', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (function* () { yield* { *[Symbol.iterator]() { act(sessionPage); yield 1; } }; })() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('yield spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: [...(function* () { yield* { *[Symbol.iterator]() { act(sessionPage); yield 1; } }; })()] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('yield plain', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from((function* () { yield { *[Symbol.iterator]() { act(sessionPage); yield 1; } }; })()) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection json', async ({ page }) => {
  console.log('%j', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection css', async ({ page }) => {
  console.log('%c', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection decimal', async ({ page }) => {
  console.log('%d', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection int', async ({ page }) => {
  console.log('%i', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection float', async ({ page }) => {
  console.log('%f', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection object', async ({ page }) => {
  console.log('%o', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection deep', async ({ page }) => {
  console.log('%O', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection string', async ({ page }) => {
  console.log('%s', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection escaped', async ({ page }) => {
  console.log('%%j', { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection extra', async ({ page }) => {
  console.log('%j', 1, { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inspection mixed', async ({ page }) => {
  console.log('%j %o', 1, { [inspect.custom]() { return 'shown'; }, x: 1 });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
