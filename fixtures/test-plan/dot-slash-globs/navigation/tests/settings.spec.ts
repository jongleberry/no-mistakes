import { test } from '@playwright/test';
import { SettingsPage } from './settings-page';

test('opens settings', async ({ page }) => {
  await new SettingsPage(page).open();
});
