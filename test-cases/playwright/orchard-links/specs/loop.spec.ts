import { test } from '@playwright/test';

test('loop', async ({ page }) => {
  await page.goto('/loop');
});
