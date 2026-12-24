import { test as base } from 'company-test-kit';
import { SettingsPage } from '../pages/settings-page';

const test = base.extend({
  settings: async ({ page }, use) => {
    await use(new SettingsPage(page));
  },
});

test('opens settings', async ({ settings, companyPage }) => {
  await settings.open();
  await companyPage.start();
});
