import { test, expect } from '@playwright/test';
import { open } from '../helpers/nav';

test('t', async ({ page }) => {
  await open(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await open(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
