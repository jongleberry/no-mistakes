import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

let settings: SettingsPage;

test.beforeEach(async ({ page }) => {
  settings = new SettingsPage(page);
});

test('opens billing', async () => {
  await test.step('open', async () => {
    await settings.openBilling();
  });
});
