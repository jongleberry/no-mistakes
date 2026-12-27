import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const rows: string[];
declare const user: { name: string } | undefined;
declare const ok: boolean;
declare function schedule(fn: (p: Page) => Promise<void>, enabled?: boolean): Promise<void>;

test('arguments', async ({ page }) => {
  await page.goto('/catalog');
  console.log(rows.length > 0, !ok, user?.name, rows[0], rows.length + 1);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ hasRows: rows.length > 0, missing: !ok, name: user?.name, first: rows[0] });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array', async ({ page }) => {
  await page.goto('/catalog');
  console.log([rows.length > 0, !ok, user?.name, rows[0]]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested spreads', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ ...(user ?? {}), [rows[0]]: [...(ok ? rows : []), { count: rows.length + 1 }] });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('direct', async ({ page }) => {
  await page.goto('/catalog');
  console.log(ok && page.goto('/garden'));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ result: !page.reload() });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array', async ({ page }) => {
  await page.goto('/catalog');
  console.log([ok ? page.goto('/garden') : null]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('key', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ [String(!page.reload())]: ok });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ ...(ok && { result: page.reload() }) });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log([ok && schedule(open)]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline callback behind a condition', async ({ page }) => {
  await page.goto('/catalog');
  console.log({ result: ok && schedule((p) => visit(p)) });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function visit(p: Page): Promise<void>;

test('callback alongside an ordinary expression', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log([schedule(open, !ok)]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare class Batch { constructor(value: unknown); }

test('ordinary constructor', async ({ page }) => {
  await page.goto('/catalog');
  console.log([ok && new Batch(rows.length > 0)]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('constructor with callback', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log({ result: ok && new Batch(open) });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
