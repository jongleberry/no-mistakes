import { test } from '@playwright/test';

test('away', async ({ page }) => {
  await page.goto('/away');
});
