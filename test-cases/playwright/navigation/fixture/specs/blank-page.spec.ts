import { test } from '@playwright/test';

test('opens no page of the app', async ({ page }) => {
  await page.goto('about:blank');
  await page.goto('data:text/html,<p>hello</p>');
});
