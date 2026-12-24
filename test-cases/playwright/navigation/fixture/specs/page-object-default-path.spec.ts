import { test } from '@playwright/test';
import { WelcomePage } from '../pages/welcome-page';

test('opens the welcome page', async ({ page }) => {
  await new WelcomePage(page).open();
});
