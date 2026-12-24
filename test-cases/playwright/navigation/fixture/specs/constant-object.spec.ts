import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

test('opens pricing', async ({ page }) => {
  await page.goto(ROUTES.pricing);
});
