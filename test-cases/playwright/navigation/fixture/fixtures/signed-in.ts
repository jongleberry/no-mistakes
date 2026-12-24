import { mergeTests } from '@playwright/test';
import { test as automatic } from './automatic';
import { test as pages } from './test';

export const test = mergeTests(automatic, pages).extend({
  page: async ({ page }, use) => {
    await page.goto('/sign-in');
    await use(page);
  },
});
