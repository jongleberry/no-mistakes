import { test } from '@playwright/test';
import { OrderTargetPage } from '../pages/setter-pages';

test('opens the order of the environment', async ({ page }) => {
  const orders = new OrderTargetPage(page);
  orders.target = process.env.ORDER ?? 'last';
  await orders.open();
});
