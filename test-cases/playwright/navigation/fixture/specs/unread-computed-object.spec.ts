import { test } from '@playwright/test';

const name = process.env.PAGE_NAME ?? 'first';
const paths = { [name]: '/named', fixed: '/fixed' };

test('opens pages', async ({ page }) => {
  await page.goto(paths.fixed);
  await page.goto(paths[name]);
  await page.goto(new URL('/url', 'http://localhost:3000').href);
});
