import { test } from '@playwright/test';
import { openReports } from '../helpers/navigation';
import { SettingsPage } from '../pages/settings-page';

test('opens settings', async ({ page }) => {
  const settings = new SettingsPage(page);
  const open = settings.open.bind(settings);
  await open();
  await openReports.call(undefined, page);
});
