import { test, expect } from '@playwright/test';
import { openThrough } from '../helpers/chain';

test('two navigations', async ({ page }) => {
  await openThrough(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await openThrough(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openThrough(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
