import { test } from '@playwright/test';

test('direct visit', async ({ page }) => {
  await page.goto('/orchard');
});
