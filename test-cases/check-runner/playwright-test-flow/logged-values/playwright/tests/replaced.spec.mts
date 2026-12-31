import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;

test('replaced length getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: Array.from({ get length() { return act(sessionPage); }, length: 0 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('replaced entry key getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: Object.fromEntries([{ get 0() { return { toString() { return act(sessionPage); } }; }, 0: 'key', 1: 1 }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
