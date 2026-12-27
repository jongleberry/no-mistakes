import { test } from '@playwright/test';

test('old', async ({ page }) => {
  await page.goto('/old');
});
