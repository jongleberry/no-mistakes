import { test } from '@playwright/test';

const { home, ...others } = { home: '/home', faq: '/faq' };
const [, ...later] = ['/first', '/second'];

test('opens the other pages', async ({ page }) => {
  await page.goto(others.faq);
  // The positions in the rest are not computed, so every item counts.
  await page.goto(later[0]);
});
