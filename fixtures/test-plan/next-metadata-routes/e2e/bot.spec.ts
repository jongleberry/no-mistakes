import { test, expect } from '@playwright/test';

test('robots', async ({ page }) => {
  const response = await page.request.get('/robots.txt');
  expect(await response.text()).toContain('/map.xml');
});
