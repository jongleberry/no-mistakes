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
