import { expect, test } from '../fixtures.mts';

test('awaited locator-named call in condition stays incomplete', async ({ page, ordersPage }) => {
  if (await ordersPage.filter('open')) {
    console.log('open');
  }
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
});

test('awaited locator-named call in template stays incomplete', async ({ page, ordersPage }) => {
  const label = `${await ordersPage.first()}`;
  console.log(label);
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
});

test('awaited locator-named call in array stays incomplete', async ({ page, ordersPage }) => {
  const rows = [await ordersPage.first()];
  console.log(rows);
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
});

test('non-awaited locator-named calls in condition template and array stay clean', async ({ page, ordersPage }) => {
  if (ordersPage.filter('open')) {
    console.log('open');
  }
  const label = `${ordersPage.first()}`;
  const rows = [ordersPage.first()];
  console.log(label, rows);
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
