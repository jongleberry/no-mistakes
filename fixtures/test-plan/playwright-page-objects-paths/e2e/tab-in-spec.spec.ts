import { test } from '@playwright/test';

test('opens the tab under test', async ({ page }) => {
  await page.goto(`/settings/${process.env.SETTINGS_TAB}`);
});
