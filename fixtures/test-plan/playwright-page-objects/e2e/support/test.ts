import { test as base } from '@playwright/test';
import { SettingsPage } from '../settings-page';

export const test = base.extend<{ settingsPage: SettingsPage; inbox: void }>({
  settingsPage: async ({ page }, use) => {
    await use(new SettingsPage(page));
  },
  inbox: async ({ page }, use) => {
    await page.goto('/inbox');
    await use();
  },
});
