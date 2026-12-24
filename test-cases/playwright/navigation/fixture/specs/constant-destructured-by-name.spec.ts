import { test } from '@playwright/test';

const PATHS: Record<string, string> = { news: '/news', shop: '/shop' };
const { [process.env.AREA ?? 'news']: path } = PATHS;

test('opens the area', async ({ page }) => {
  await page.goto(path);
});
