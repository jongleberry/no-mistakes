import { test } from '@playwright/test';

test('clean page', async ({ page }) => {
  await page.goto('/clean');
});
