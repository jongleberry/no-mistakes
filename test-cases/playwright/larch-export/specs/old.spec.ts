import { test } from '@playwright/test';

test('direct visit followed by two aliases of the same page', async ({ page }) => {
  await page.goto('/orchard');
  await page.goto('/OLD?season=spring');
  await page.goto('/market');
});
