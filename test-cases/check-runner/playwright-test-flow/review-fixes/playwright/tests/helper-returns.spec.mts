import { expect, test } from '../fixtures.mts';
import {
  firstVisibleItem,
  firstVisibleName,
  maybeOrder,
  maybeOrderId,
} from '../helpers/loops.mts';

declare const flag: boolean;

test('helper returning loop item string stays clean', async ({ page }) => {
  await page.goto('/orders');
  const name = await firstVisibleName(page, ['Orders', 'Summary']);
  await expect(page.getByText(name)).toBeVisible();
  await page.getByRole('button').click();
});

test('helper conditionally returning custom fixture field stays clean', async ({
  page,
  ordersPage,
}) => {
  await page.goto('/orders');
  const id = await maybeOrderId(page, ordersPage, flag);
  console.log(id);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited call on helper returning loop item stays incomplete', async ({
  page,
  ordersPage,
}) => {
  await page.goto('/orders');
  const po = await firstVisibleItem(page, [ordersPage]);
  await po.open();
  await expect(page.getByRole('heading')).toBeVisible();
});

test('awaited call on helper returning custom fixture stays incomplete', async ({
  page,
  ordersPage,
}) => {
  await page.goto('/orders');
  const po = await maybeOrder(page, ordersPage, flag);
  await po.open();
  await expect(page.getByRole('heading')).toBeVisible();
});
