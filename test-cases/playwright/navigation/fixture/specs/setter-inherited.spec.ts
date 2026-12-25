import { test } from '@playwright/test';
import { OrderTargetPage } from '../pages/setter-pages';

test('opens one order', async ({ page }) => {
  const orders = new OrderTargetPage(page);
  orders.choose('one');
  await orders.open();
});
