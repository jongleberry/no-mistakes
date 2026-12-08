import { test } from '@playwright/test';

test('users', async ({ page }) => {
  await page.goto('/users');
});
