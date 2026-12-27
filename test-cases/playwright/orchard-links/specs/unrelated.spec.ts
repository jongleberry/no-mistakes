import { test } from '@playwright/test';

test('unrelated', async ({ page }) => {
  await page.goto('/unrelated');
});
