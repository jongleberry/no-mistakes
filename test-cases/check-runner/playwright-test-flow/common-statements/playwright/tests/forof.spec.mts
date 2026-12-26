import { expect, test } from '@playwright/test';

test('forof', async ({ page }) => {
  await page.goto('/a');
  for (const n of ['x', 'y']) {
    await expect(page.getByText(n)).toBeVisible();
  }
  await page.goto('/b');
  await expect(page.locator('h1')).toBeVisible();
});
