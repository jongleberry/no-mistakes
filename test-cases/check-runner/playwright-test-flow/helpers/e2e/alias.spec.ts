import { test, expect } from '@playwright/test';
import { open as go } from '@helpers/nav';

test('two navigations', async ({ page }) => {
  await go(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await go(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await go(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
