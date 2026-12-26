import { test } from '@playwright/test';

test('existing route', async ({ page }) => {
  await page.goto('/notes/5');
});
