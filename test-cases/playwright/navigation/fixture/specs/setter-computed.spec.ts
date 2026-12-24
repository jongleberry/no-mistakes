import { test } from '@playwright/test';
import { OrderTargetPage } from '../pages/setter-pages';

test('fills in every field', async ({ page }) => {
  const orders = new OrderTargetPage(page);
  for (const key of ['target']) {
    orders[key] = 'three';
  }
  await orders.open();
});
