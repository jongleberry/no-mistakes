import { test } from '@playwright/test';
test('partial alias', async ({ page }) => {
  const suffix = process.env.LARCH_SUFFIX;
  await page.goto(`/LI${suffix}`);
});
