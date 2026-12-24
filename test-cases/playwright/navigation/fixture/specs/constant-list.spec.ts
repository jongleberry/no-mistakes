import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

for (const path of ['/terms', '/privacy', ROUTES.team]) {
  test(`opens ${path}`, async ({ page }) => {
    await page.goto(path);
  });
}
