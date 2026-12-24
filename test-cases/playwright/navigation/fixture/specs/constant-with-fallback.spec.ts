import { test } from '@playwright/test';

const base = process.env.BASE_URL ?? 'http://localhost:3000';

test('opens the changelog', async ({ page }) => {
  await page.goto(`${base}/changelog`);
});
