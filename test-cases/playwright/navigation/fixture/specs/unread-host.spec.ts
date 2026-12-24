import { test } from '@playwright/test';

test('opens another port', async ({ page }) => {
  await page.goto(`http://localhost:${process.env.PORT}/settings`);
});
