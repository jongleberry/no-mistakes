import { test } from 'company-test-kit';
import type { SettingsPage } from '../pages/settings-page';

async function openSettings(settings: SettingsPage) {
  await settings.open();
}

test('opens settings', async ({ settings }) => {
  await openSettings(settings);
});
