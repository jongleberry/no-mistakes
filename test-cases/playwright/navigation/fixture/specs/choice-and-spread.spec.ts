import { test } from '@playwright/test';

test('opens the page of the device', async ({ page, isMobile }) => {
  const options = { path: '/wide', ...(isMobile && { path: '/narrow' }) };
  await page.goto(options.path);
});
