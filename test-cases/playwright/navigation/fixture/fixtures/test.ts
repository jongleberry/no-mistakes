import { test as base } from '@playwright/test';
import { AccountPage } from '../pages/account-page';
import { SettingsPage } from '../pages/settings-page';

type Fixtures = {
  accountPage: AccountPage;
  settingsPage: SettingsPage;
  openedInbox: void;
};

export const test = base.extend<Fixtures>({
  accountPage: async ({ page }, use) => {
    await use(new AccountPage(page));
  },
  settingsPage: async ({ page }, use) => {
    const settings = new SettingsPage(page);
    await use(settings);
  },
  openedInbox: async ({ page }, use) => {
    await page.goto('/inbox');
    await use();
  },
});

export { expect } from '@playwright/test';
