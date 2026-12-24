import { test as base } from '@playwright/test';

export const test = base.extend<{ consent: void; tour: void; locale: string }>({
  locale: ['en', { option: true }],
  consent: [
    async ({ page }, use) => {
      await page.goto('/consent');
      await use();
    },
    { auto: true },
  ],
  tour: [
    async ({ page }, use) => {
      await page.goto('/tour');
      await use();
    },
    { auto: false },
  ],
});
