import { test, expect } from '@playwright/test';

test('static metadata', async ({ page }) => {
  expect((await page.request.get('/robots.txt')).ok()).toBe(true);
});
