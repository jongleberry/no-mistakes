import { test } from '@playwright/test';

const urls = {} as Record<string, string>;
Object.assign(urls, { home: '/home' });

test('opens home', async ({ page }) => {
  await page.goto(urls.home);
});
