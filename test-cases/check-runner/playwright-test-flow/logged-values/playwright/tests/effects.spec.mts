import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('add', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box.value += 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bit', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box['value'] &= 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('increment', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box.value++) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('decrement', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (--box.value) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('ordinary increment', async ({ page }) => {
  const box = { value: 0 };
  const result = { n: box.value++ };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator all', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all({ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator from', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Array.from({ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: [...{ *[Symbol.iterator]() { act(sessionPage); } }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator argument', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Math.max(...{ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([act]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound iterator', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const values = { *[Symbol.iterator]() { act(sessionPage); } };
  const result = { pending: Promise.all(values) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bind direct', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { runner: { bind(fn: (page: Page) => unknown) { fn(sessionPage); } }, saved: act };
  box.runner.bind(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bind alias', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { runner: { bind(fn: (page: Page) => unknown) { fn(sessionPage); } }, saved: act };
  const runner = box.runner; runner.bind(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored bound', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const bound = act.bind(null);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Object.is', async ({ page }) => {
  items.filter((p: Page) => Object.is(p, sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isNaN', async ({ page }) => {
  items.filter((p: Page) => Number.isNaN(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isFinite', async ({ page }) => {
  items.filter((p: Page) => Number.isFinite(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isInteger', async ({ page }) => {
  items.filter((p: Page) => Number.isInteger(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isSafeInteger', async ({ page }) => {
  items.filter((p: Page) => Number.isSafeInteger(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entries iterator', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries({ *[Symbol.iterator]() { act(sessionPage); yield ['x', 1]; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entries key', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([[{ toString: () => act(sessionPage) }, 1]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entries stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([['x', act]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter direct', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }['started'] = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter compound', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }.started += 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter update', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }.started++) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter logical', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }.started ||= 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter destructured', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ([{ set started(value: number) { act(sessionPage); } }.started] = [1]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }.other = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ({ set started(value: number) { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('static setter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ((class { static set started(value: number) { act(sessionPage); } }).started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound setter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { set started(value: number) { act(sessionPage); } };
  const result = { data: (box.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assign setter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({ set started(value: number) { act(sessionPage); } }, { started: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log([...{ *[Symbol.iterator]() { act(sessionPage); } }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log({ rows: [...{ *[Symbol.iterator]() { act(sessionPage); } }] });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log deep', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log([[...{ *[Symbol.iterator]() { act(sessionPage); } }]]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log inert spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log([... [act]]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('clone object', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: structuredClone({ nested: { get value() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('clone array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: structuredClone({ nested: [{ get value() { return act(sessionPage); } }] }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('clone shallow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { copy: Object.values({ nested: { get value() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('returned arrow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (() => act)()(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('returned block', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (function () { return act; })()(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('returned nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (() => () => act(sessionPage))()() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('returned tag', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (() => act)()`hi` };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('returned stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { started: (() => act)() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator discarded', async ({ page }) => {
  items.map(function* (p: Page) { p.getByRole('button').click(); yield 1; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator async', async ({ page }) => {
  items.map(async function* (p: Page) { p.getByRole('button').click(); yield 1; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator saved', async ({ page }) => {
  const saved = items.map(function* (p: Page) { p.getByRole('button').click(); yield 1; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator advanced', async ({ page }) => {
  items.map(function* (p: Page) { p.getByRole('button').click(); yield 1; })[0].next();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('generator each', async ({ page }) => {
  items.forEach(function* (p: Page) { p.getByRole('button').click(); yield 1; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise method', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([{ then() { act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise field', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([{ then: () => act(sessionPage) }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([{ get then() { act(sessionPage); } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([...[{ then() { act(sessionPage); } }]]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise stored', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([{ open: () => act(sessionPage) }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('direct thenable', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  await Promise.all([{ then() { act(sessionPage); } }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format %s', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%s', { toString() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format %j', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%j', { toJSON() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format %d', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%d', { valueOf() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format %%s', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%%s', { toString() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format %o', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%o', { toString() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format nested', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const value = { log: console.info('%o %j', 1, { row: { toJSON: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('format ordinary', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log('%s', { open: () => act(sessionPage) });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound thenable', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const entry = { then() { act(sessionPage); } };
  await Promise.all([entry]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound thenable array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const values = [{ then() { act(sessionPage); } }];
  await Promise.all(values);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound format', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const fmt = '%s';
  console.log(fmt, { toString() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('template format', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  console.log(`%j`, { toJSON() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound inert array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const entries = [act];
  const result = { promise: Promise.all(entries) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
