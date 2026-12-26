import { test } from '@playwright/test';

test('about page', async ({ page }) => {
  await page.goto('/about');
});
