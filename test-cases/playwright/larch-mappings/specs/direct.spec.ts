import { test } from '@playwright/test';

test('direct', async ({ page }) => {
  await page.goto('/trees/42');
});
