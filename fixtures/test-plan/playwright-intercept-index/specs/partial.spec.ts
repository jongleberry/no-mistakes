import { test } from '@playwright/test';

test('configured feeds', async ({ page }) => {
  await page.goto(`/feed/today/${process.env.SECTION}`);
  await page.goto(`/feed/${process.env.DAY}/recent`);
  await page.goto(`/${process.env.CHANNEL}/today/recent`);
});
