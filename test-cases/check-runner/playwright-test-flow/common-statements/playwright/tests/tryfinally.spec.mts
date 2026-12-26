import { expect, test } from '@playwright/test';

test('tryfinally', async ({ page }) => {
  try {
    await page.goto('/a');
    await expect(page.locator('h1')).toBeVisible();
  } finally {
    await page.unroute('**/*');
  }
  await page.goto('/b');
  await expect(page.locator('h1')).toBeVisible();
});
