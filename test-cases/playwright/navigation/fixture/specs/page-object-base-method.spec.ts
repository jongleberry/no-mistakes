import { test } from '@playwright/test';
import { OrderPage } from '../pages/order-page';

test('visits orders', async ({ page }) => {
  await new OrderPage(page).visit();
});
