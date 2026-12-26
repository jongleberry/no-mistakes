import { test } from '@playwright/test';
test('aliases', async ({ page }) => {
  await page.goto('/PAST');
  await page.goto('/LIST');
  await page.goto('/photo');
});
