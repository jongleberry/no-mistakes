import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

test('saves settings', async ({ page }) => {
  const settings = new SettingsPage(page);
  await settings.open();
  await settings.save();
});
