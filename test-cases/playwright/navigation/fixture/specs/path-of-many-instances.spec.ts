import { test } from '@playwright/test';
import { Sheets } from '../pages/shared-pages';

test('opens the last cell', async ({ page }) => {
  await new Sheets(page).last.open();
});
