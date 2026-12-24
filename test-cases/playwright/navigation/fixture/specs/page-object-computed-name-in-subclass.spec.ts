import { test } from '@playwright/test';
import { DisposableSettingsPage } from '../pages/welcome-page';

test('opens settings', async ({ page }) => {
  await using settings = new DisposableSettingsPage(page);
  await settings.open();
});
