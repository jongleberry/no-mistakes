import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

const method = process.env.SETTINGS_METHOD as 'open' | 'openBilling';

test('runs the chosen method', async ({ page }) => {
  await new SettingsPage(page)[method]();
});
