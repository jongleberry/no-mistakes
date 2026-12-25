import { test } from '@playwright/test';
import { OrderPage } from '../pages/order-page';

test('opens all orders', async ({ page }) => {
  await new OrderPage(page).open();
});
