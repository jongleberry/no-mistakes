import { test } from '@playwright/test';
import { HOME } from 'company-routes';

test('opens a package route', async ({ page }) => {
  await page.goto(HOME);
});
