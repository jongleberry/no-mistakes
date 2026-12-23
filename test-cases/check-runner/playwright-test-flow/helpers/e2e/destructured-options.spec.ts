import { test, expect } from '@playwright/test';
import { openDestructured } from '../helpers/options';

test('two navigations', async ({ page }) => {
  await openDestructured(page, { url: '/a?x=1' });
  await expect(page.locator('h1')).toBeVisible();
  await openDestructured(page, { url: '/b' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openDestructured(page, { url: '/a' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
