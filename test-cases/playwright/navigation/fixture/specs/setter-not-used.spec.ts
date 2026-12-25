import { test } from '@playwright/test';
import { OrderTargetPage } from '../pages/setter-pages';

test('opens the orders', async ({ page }) => {
  await new OrderTargetPage(page).open();
});
