import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

for (const method of ['open', 'openBilling'] as const) {
  test(`runs ${method}`, async ({ page }) => {
    await new SettingsPage(page)[method]();
  });
}
