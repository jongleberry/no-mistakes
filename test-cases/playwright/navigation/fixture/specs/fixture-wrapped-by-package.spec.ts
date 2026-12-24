import { test as base } from '@playwright/test';
import { withCoverage } from 'company-coverage';
import { SettingsPage } from '../pages/settings-page';

const test = withCoverage(
  base.extend<{ settings: SettingsPage }>({
    settings: async ({ page }, use) => {
      await use(new SettingsPage(page));
    },
  }),
);

test('opens settings', async ({ settings }) => {
  await settings.open();
});
