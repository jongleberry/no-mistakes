import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
class Report {
  constructor(readonly page: Page) {}
  toString() { this.page.reload(); return 'report'; }
  valueOf() { this.page.reload(); return 1; }
}

test('map string', async ({ page }) => {
  const run = (item: Report) => [item].map(String);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('map number', async ({ page }) => {
  const run = (item: Report) => [item].map(Number);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('flatMap', async ({ page }) => {
  const run = (item: Report) => [item].flatMap(String);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('filter', async ({ page }) => {
  const run = (item: Report) => [item].filter(Number);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('each', async ({ page }) => {
  const run = (item: Report) => [item].forEach(String);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('join', async ({ page }) => {
  const run = (item: Report) => [item].join(',');
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('toString', async ({ page }) => {
  const run = (item: Report) => [item].toString();
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default sort', async ({ page }) => {
  const run = (item: Report) => [item, item].sort();
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sorted copy', async ({ page }) => {
  const run = (item: Report) => [item, item].toSorted();
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('mapped alias', async ({ page }) => {
  const run = (item: Report) => [item].slice().map(String);
  const ignored = run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('plain mapper', async ({ page }) => {
  const run = (item: string) => [item].map(String);
  const result = run('Garden');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('plain join', async ({ page }) => {
  const run = (item: string) => [item].join(',');
  const result = run('Garden');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('plain sort', async ({ page }) => {
  const run = (item: string) => [item, item].sort();
  const result = run('Garden');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind field', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: runner.bind(act) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind element', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  const result = [runner.bind(act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind template', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  const result = `${runner.bind(act)}`;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind condition', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  if (runner.bind(act)) console.log(true);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind computed', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  const result = [runner['bind'](act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('custom bind inline', async ({ page }) => {
  const runner = { bind(fn: (p: Page) => unknown) { return fn(sessionPage); } };
  const act = (p: Page) => p.getByRole('button').click();
  const result = [runner.bind(p => p.reload())];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('store bound function', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const alias = act;
  const result = [alias.bind(null, sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('store bound callback argument', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const runner = (fn: (p: Page) => unknown) => fn(sessionPage);
  const result = [runner.bind(null, act)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('invoke bound callback argument', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const runner = (fn: (p: Page) => unknown) => fn(sessionPage);
  const result = [runner.bind(null, act)()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed bind invoked', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const result = [act['bind'](null, sessionPage)()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed bind stored', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const result = [act['bind'](null, sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded json', async ({ page }) => {
  const serialize = (p: Page) => JSON.stringify(Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } }));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded string', async ({ page }) => {
  const serialize = (p: Page) => String(Object.freeze({ page: p, toString() { this.page.reload(); return 'report'; } }));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded number', async ({ page }) => {
  const serialize = (p: Page) => Number(Object.freeze({ page: p, valueOf() { this.page.reload(); return 1; } }));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded nested', async ({ page }) => {
  const serialize = (p: Page) => JSON.stringify(Object.freeze([Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } })]));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded sequence', async ({ page }) => {
  const serialize = (p: Page) => JSON.stringify((0, Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } })));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded conditional', async ({ page }) => {
  const serialize = (p: Page) => JSON.stringify(p ? Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } }) : {});
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded alias', async ({ page }) => {
  const serialize = (p: Page) => { const report = Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } }); return JSON.stringify(report); };
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('forwarded copy', async ({ page }) => {
  const serialize = (p: Page) => JSON.stringify(Object.assign({}, Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } })));
  await serialize(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('frozen data record', async ({ page }) => {
  const serialize = (title: string) => JSON.stringify(Object.freeze({ title }));
  const text = serialize('Garden');
  await text;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested frozen data', async ({ page }) => {
  const serialize = (title: string) => JSON.stringify(Object.freeze([Object.freeze({ title })]));
  const text = serialize('Garden');
  await text;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('freeze only', async ({ page }) => {
  const store = (p: Page) => Object.freeze({ page: p, toJSON() { this.page.reload(); return {}; } });
  const stored = store(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replaced via getter push', async ({ page }) => {
  const open = (p: Page) => {
    const pages = [];
    pages.__defineGetter__('push', () => (q: Page) => q.goto('/restricted'));
    return pages.push(p);
  };
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replaced via getter unshift', async ({ page }) => {
  const open = (p: Page) => {
    const pages = new Array<Page>();
    pages.__defineGetter__('unshift', () => (q: Page) => q.goto('/restricted'));
    return pages.unshift(p);
  };
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replaced via getter add', async ({ page }) => {
  const open = (p: Page) => {
    const pages = new Set<Page>();
    pages.__defineGetter__('add', () => (q: Page) => q.goto('/restricted'));
    return pages.add(p);
  };
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replaced via getter set', async ({ page }) => {
  const open = (p: Page) => {
    const pages = new Map<string, Page>();
    pages.__defineGetter__('set', () => (_key: string, q: Page) => q.goto('/restricted'));
    return pages.set('tab', p);
  };
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions awaited', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  await Promise.all([act]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions unawaited', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const batch = Promise.all([act]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions await later', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const batch = Promise.all([act]); const [later] = await batch;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions bound list', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const actions = [act]; await Promise.all(actions);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions nested', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const obj = { batch: Promise.all([act]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions inline', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  await Promise.all([() => page.reload()]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions resolved call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const [later] = await Promise.all([act]); later(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions delayed call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const batch = Promise.all([act]); const [later] = await batch; later(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions bound list call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const actions = [act]; const [later] = await Promise.all(actions); later(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions inline call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const [later] = await Promise.all([() => page.reload()]); later();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions immediate call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  await Promise.all([act(sessionPage)]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise functions nested immediate call', async ({ page }) => {
  const act = (p: Page) => { p.getByRole('button').click(); };
  const obj = { batch: Promise.all([act(sessionPage)]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
