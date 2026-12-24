import { test } from '@playwright/test';
import { HELP } from '../constants/routes';

test('opens an article', async ({ page }) => {
  await page.goto(`${HELP}/install`);
  await page.goto(HELP + '/upgrade');
});
