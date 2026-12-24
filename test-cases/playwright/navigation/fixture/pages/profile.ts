import type { Page } from '@playwright/test';

export const profilePage = (page: Page) => ({
  async open() {
    await page.goto('/profile');
  },
  async edit() {
    await page.goto('/profile/edit');
  },
});
