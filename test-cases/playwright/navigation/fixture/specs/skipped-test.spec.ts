import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

test.skip('opens settings', async ({ page }) => {
  await new SettingsPage(page).open();
});

test.fixme('unavailable project route', async ({ page }) => {
  await page.goto('42');
});

test.describe.skip('billing', () => {
  test('opens billing', async ({ page }) => {
    await new SettingsPage(page).openBilling();
  });
});
