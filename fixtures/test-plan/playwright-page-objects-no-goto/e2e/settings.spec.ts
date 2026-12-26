import { test } from '@playwright/test';
import { SettingsPage } from './settings-page';

test('settings', async ({ page }) => {
  await new SettingsPage(page).open();
});
