import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

test('opens settings', async ({ page, isMobile }) => {
  if (isMobile) return;
  await new SettingsPage(page).open();
});
