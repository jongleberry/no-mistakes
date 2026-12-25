import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

test.skip('opens settings', async ({ page }) => {
  await new SettingsPage(page).open();
});

test.describe.skip('billing', () => {
  test('opens billing', async ({ page }) => {
    await new SettingsPage(page).openBilling();
  });
});
