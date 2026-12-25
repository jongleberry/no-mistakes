import { test } from '@playwright/test';
import { OrderTargetPage } from '../pages/setter-pages';

test('opens the target', async ({ page }) => {
  const orders = new OrderTargetPage(page);
  orders.target = 'two';
  await orders.openTarget();
});
