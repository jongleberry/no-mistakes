import { test, expect } from '@playwright/test';
import { openConcise } from '../helpers/nav';

test('two navigations', async ({ page }) => {
  await openConcise(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await openConcise(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openConcise(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
