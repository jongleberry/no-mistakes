import { test } from '@playwright/test';
import { HELP } from '../constants/routes';

test('opens help', async ({ page }) => {
  await page.goto(HELP);
});
