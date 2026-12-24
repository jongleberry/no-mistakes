import { test } from '@playwright/test';

test('opens the page', async ({ page }) => {
  await page.goto('/private');
});
