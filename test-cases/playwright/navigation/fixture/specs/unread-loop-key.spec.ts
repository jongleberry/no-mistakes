import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

test('opens keys', async ({ page }) => {
  for (const key in ROUTES) {
    await page.goto(key);
  }
});
