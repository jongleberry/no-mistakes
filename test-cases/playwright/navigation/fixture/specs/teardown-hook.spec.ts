import { test } from '@playwright/test';
import { SettingsPage } from '../pages/settings-page';

test.afterEach(async ({ page }) => {
  await new SettingsPage(page).open();
});

test('does nothing', async () => {});
