import { test, expect } from '@playwright/test';
import { openStar } from '../helpers/barrel';

test('two navigations', async ({ page }) => {
  await openStar(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await openStar(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openStar(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
