import { expect, test } from '../fixtures.mts';

declare const labels: string[];

test('set', async ({ page }) => {
  await page.goto('/catalog');
  const seen = new Set<string>();
  labels.forEach((l) => seen.add(l));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array', async ({ page }) => {
  await page.goto('/catalog');
  const out: string[] = [];
  labels.forEach((l) => out.push(l.trim()));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('map', async ({ page }) => {
  await page.goto('/catalog');
  const index = new Map<string, string>();
  labels.forEach((l) => index.set(l, l.trim()));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('page operation', async ({ page }) => {
  await page.goto('/catalog');
  const out: unknown[] = [];
  labels.forEach((l) => out.push(page.goto(l)));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('a custom receiver does not inherit Set semantics', async ({ page }) => {
  await page.goto('/catalog');
  const Set = CustomSet;
  const seen = new Set();
  labels.forEach((l) => seen.add(l));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare class CustomSet { add(label: string): Promise<void>; }
