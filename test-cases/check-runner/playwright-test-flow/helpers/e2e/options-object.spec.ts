import { test, expect } from '@playwright/test';
import { openWith } from '../helpers/options';

test('two navigations', async ({ page }) => {
  await openWith({ page, url: '/a?x=1' });
  await expect(page.locator('h1')).toBeVisible();
  await openWith({ page, url: '/b' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openWith({ page, url: '/a' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
