import { test } from '@playwright/test';
import { SettingsPage } from './support/pages';

test('opens settings', async ({ page }) => {
  await new SettingsPage(page).open();
});
