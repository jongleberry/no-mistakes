import { test, expect } from '@playwright/test';
import visit from '../helpers/anonymous';

test('two navigations', async ({ page }) => {
  await visit(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await visit(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await visit(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
