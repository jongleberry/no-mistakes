import { expect, test } from '@playwright/test';

test('withroute', async ({ page }) => {
  await page.route('**/x', async (route) => {
    await route.fulfill({ json: {} });
  });
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.goto('/b');
  await expect(page.locator('h1')).toBeVisible();
});
