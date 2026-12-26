import { test } from '@playwright/test';
test('exact page', async ({ page }) => {
  await page.goto('/list');
});
