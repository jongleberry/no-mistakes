import { test } from '@playwright/test';

test('latin1 page', async ({ page }) => {
  await page.goto('/latin1');
});
