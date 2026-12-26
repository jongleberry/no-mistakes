import { test } from '@playwright/test';

test('possible alias', async ({ page }) => {
  const slug = process.env.LARCH_PATH;
  await page.goto(`/${slug}`);
});
