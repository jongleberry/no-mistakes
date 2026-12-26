import { test } from '@playwright/test';
import SettingsPage = require('./settings-page');

test('settings', async ({ page }) => {
  await new SettingsPage(page).open();
});
