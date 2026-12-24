import { test } from '@playwright/test';
import { LoginPage } from '@fixture/pages';

test('opens the page', async ({ page }) => {
  await new LoginPage(page).openPrivate();
});
