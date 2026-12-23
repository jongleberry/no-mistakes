import { test, expect } from '@playwright/test';
import { openArrow } from '../helpers/nav';

test('two navigations', async ({ page }) => {
  await openArrow(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await openArrow(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openArrow(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
