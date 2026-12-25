import { test } from '@playwright/test';
import { AccountPage } from '../pages';

test('opens the account', async ({ page }) => {
  await AccountPage.openFor(page);
});
