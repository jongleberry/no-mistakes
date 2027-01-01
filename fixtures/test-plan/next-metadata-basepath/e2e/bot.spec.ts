import { test, expect } from '@playwright/test';

test('robots', async ({ page }) => {
  const response = await page.request.get('/docs/robots.txt');
  expect(response.ok()).toBe(true);
});
