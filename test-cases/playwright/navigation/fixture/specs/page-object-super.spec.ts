import { test } from '@playwright/test';
import { OrderPage } from '../pages/order-page';

test('opens the base page', async ({ page }) => {
  await new OrderPage(page).openWithBase();
});
