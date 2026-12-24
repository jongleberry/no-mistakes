import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

test('opens a member', async ({ page }) => {
  await page.goto(ROUTES.member('ada'));
});
