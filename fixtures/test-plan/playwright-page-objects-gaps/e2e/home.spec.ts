import { test } from '@playwright/test';
import { HomePage } from './support/pages';

test('opens home', async ({ page }) => {
  await new HomePage(page).open();
});
