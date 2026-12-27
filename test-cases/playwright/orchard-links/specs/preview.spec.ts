import { test } from '@playwright/test';

test('preview', async ({ page }) => {
  await page.goto('/preview?preview=1');
});
