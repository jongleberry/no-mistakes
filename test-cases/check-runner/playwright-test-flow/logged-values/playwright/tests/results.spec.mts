import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('nested clone', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: structuredClone({ get nested() { return { get value() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested json', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: JSON.stringify({ get nested() { return { get value() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested shallow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Object.values({ get nested() { return { get value() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter call', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: ({ get run() { return act; } }).run(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: ({ get run() { return act; } })['run'](sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter static', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (class { static get run() { return act; } }).run(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter conditional', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: ({ get run() { if (items.length) return act; return () => 1; } }).run(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter save', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: ({ get run() { return act; } }).run };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unused number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number({ get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unused string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: String({ get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unused operator', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: +{ get unused() { return act(sessionPage); } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unused format', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: console.log('%s', { get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('used getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number({ get valueOf() { return () => act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await direct', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await ({ then(resolve) { act(sessionPage); resolve(1); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await frozen', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await (Object.freeze({ then(resolve) { act(sessionPage); resolve(1); } })) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await conditional', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await (items.length ? { then(resolve) { act(sessionPage); resolve(1); } } : {}) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await inherited', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await ({ __proto__: { then(resolve) { act(sessionPage); resolve(1); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await ({ open: act }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: await ([act]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replacement nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return { row: { toJSON() { return act(sessionPage); } } }; }, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replacement array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return [{ toJSON() { return act(sessionPage); } }]; }, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replacement getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return { get row() { return { toJSON() { return act(sessionPage); } }; } }; }, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replacement root', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return { toJSON() { return act(sessionPage); } }; }, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replacement unused', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ toJSON() { return 1; }, get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assign target', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({ get unused() { return act(sessionPage); } }, { x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assign source', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({}, { get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assign later', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({}, {}, { get unused() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ nested: { get value() { return act(sessionPage); }, other: 1 } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ nested: { get value() { return act(sessionPage); }, other: 1 } })['nested']['value'] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: [{ get value() { return act(sessionPage); }, other: 1 }][0].value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read class', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (class { static nested = { get value() { return act(sessionPage); }, other: 1 } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ nested: { get value() { return act(sessionPage); }, other: 1 } }).nested.other };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('read callable', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ nested: { value: act } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chain read', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: ({ get nested() { return { get value() { return act(sessionPage); } }; } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chain static', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: (class { static get nested() { return { get value() { return act(sessionPage); } }; } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chain stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { value: ({ get nested() { return { value: act }; } }).nested.value };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Number stop', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number({ valueOf() { return 1; }, toString() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Number continue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number({ valueOf() { return {}; }, toString() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('String stop', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: String({ toString() { return 1; }, valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('String continue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: String({ toString() { return {}; }, valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter different', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({ set started(value: number) { act(sessionPage); } }, { x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter later', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({ set started(value: number) { act(sessionPage); } }, { x: 1 }, { started: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter empty', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({ set started(value: number) { act(sessionPage); } }, {}) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { iterator: (function* () { act(sessionPage); yield 1; })() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator async', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { iterator: (async function* () { act(sessionPage); yield 1; })() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator advanced', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { iterator: (function* () { act(sessionPage); yield 1; })().next() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator default', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { iterator: (function* (n = act(sessionPage)) { yield n; })() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { iterator: [...(function* () { act(sessionPage); yield 1; })()] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint template', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: `item ${{ toString: () => 'ok', valueOf: () => act(sessionPage) }}` };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: { [{ toString: () => 'ok', valueOf: () => act(sessionPage) }]: 1 } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint index', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: items[{ toString: () => 'ok', valueOf: () => act(sessionPage) }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint in', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: { toString: () => 'ok', valueOf: () => act(sessionPage) } in {} };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint entry', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([[{ toString: () => 'ok', valueOf: () => act(sessionPage) }, 1]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string hint string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: String({ toString: () => 'ok', valueOf: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('function primitive', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ valueOf: function () { return 1; }, toString: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('regexp is an object', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ valueOf() { return /x/; }, toString: () => act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
