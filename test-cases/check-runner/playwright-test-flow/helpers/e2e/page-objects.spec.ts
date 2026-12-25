import { test, expect } from '@playwright/test';
import { Orders } from '../pages/orders';
import { showOrders, showOrdersAt } from '../helpers/object';

test('method that calls a helper', async ({ page }) => {
  const orders = new Orders(page);
  await orders.show();
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('page object passed to a helper', async ({ page }) => {
  await showOrders(new Orders(page));
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('method with a parameter', async ({ page }) => {
  await showOrdersAt(new Orders(page));
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
