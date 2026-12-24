import { test as base, type Page } from '@playwright/test';

type Use = () => Promise<void>;

const consentFixtures = {
  consent: [
    async ({ page }: { page: Page }, use: Use) => {
      await page.goto('/consent');
      await use();
    },
    { auto: true },
  ],
  tour: [
    async ({ page }: { page: Page }, use: Use) => {
      await page.goto('/tour');
      await use();
    },
    { auto: false },
  ],
} as const;

export const test = base.extend({ ...consentFixtures });
