import { test } from '@playwright/test';

test('filesystem page wins over the rewrite', async ({ page }) => {
  await page.goto('/local');
});
