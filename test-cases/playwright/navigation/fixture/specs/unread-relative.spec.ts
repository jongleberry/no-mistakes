import { test } from '@playwright/test';

test('opens a relative page', async ({ page }) => {
  await page.goto('./settings');
});
