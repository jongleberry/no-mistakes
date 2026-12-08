import { test } from '@playwright/test';

test('users page', async ({ page }) => {
  await page.goto('/users');
});
