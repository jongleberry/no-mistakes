import { test } from '@playwright/test';

const pages = [
  { path: '/visible', hidden: false },
  { path: '/also', hidden: true },
];

pages
  .filter((entry) => !entry.hidden)
  .forEach(({ path }) => {
    test(`opens ${path}`, async ({ page }) => {
      await page.goto(path!);
    });
  });
