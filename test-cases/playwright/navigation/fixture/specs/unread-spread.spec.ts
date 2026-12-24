import { test } from '@playwright/test';

const target = ['/spread', { timeout: 1000 }] as const;

test('opens a page', async ({ page }) => {
  await page.goto(...target);
});
