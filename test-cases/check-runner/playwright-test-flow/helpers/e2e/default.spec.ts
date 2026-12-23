import { test, expect } from '@playwright/test';
import openDefault from '../helpers/nav';

test('two navigations', async ({ page }) => {
  await openDefault(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await openDefault(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await openDefault(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
