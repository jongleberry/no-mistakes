import type { OrderPage } from '../fixtures.mts';
import { expect, test } from '../fixtures.mts';
import { openBareLoop, openReassignedLetLoop } from '../helpers/loops.mts';

declare function getOrders(): OrderPage[];

let barePo: OrderPage;

test('bare assignment target calls method in test', async ({ page }) => {
  await page.goto('/orders');
  for (barePo of getOrders()) {
    await barePo.open();
  }
  await expect(page.getByRole('heading')).toBeVisible();
});

test('reassigned let calls method in test', async ({ page }) => {
  const orders = getOrders();
  await page.goto('/orders');
  for (let item of orders) {
    await page.route('**/sync', async (route) => {
      item = orders[0];
      await route.continue();
    });
    await item.open();
  }
  await expect(page.getByRole('heading')).toBeVisible();
});

test('bare assignment target calls method in helper', async ({ page }) => {
  await page.goto('/orders');
  await openBareLoop(page, getOrders());
  await expect(page.getByRole('heading')).toBeVisible();
});

test('reassigned let calls method in helper', async ({ page }) => {
  await page.goto('/orders');
  await openReassignedLetLoop(page, getOrders());
  await expect(page.getByRole('heading')).toBeVisible();
});
