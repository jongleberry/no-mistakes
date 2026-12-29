import { test } from '@playwright/test';

test('recent feed', async ({ page }) => {
  await page.goto('/feed/today/recent');
});
