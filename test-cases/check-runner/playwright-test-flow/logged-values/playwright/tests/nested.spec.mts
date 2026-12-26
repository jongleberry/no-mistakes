import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare function visit(p: Page): Promise<void>;
declare function schedule(fn: (p: Page) => Promise<void>): Promise<void>;

test('array', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log([schedule(open)]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log({ result: schedule(open) });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('function', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log({ callbacks: [open], run() { return open; } });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('direct', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.log(schedule(open));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('calls inside spread records and arrays', async ({ page }) => {
  await page.goto('/catalog');
  const open = (p: Page) => visit(p);
  console.info({ ...{ values: [...[schedule(open)]] } });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
