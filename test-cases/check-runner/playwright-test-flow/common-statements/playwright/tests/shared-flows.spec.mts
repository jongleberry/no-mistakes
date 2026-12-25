import { expect, test } from '../fixtures.mts';
import { checkInBranch } from '../helpers/branch.mts';

const TABS = ['Open', 'Closed'];

test('branch asserts before second goto', async ({ page, isMobile }) => {
  await page.goto('/orders');
  if (isMobile) await expect(page.getByRole('button', { name: 'Menu' })).toBeVisible();
  else await expect(page.getByRole('navigation')).toBeVisible();
  await page.goto('/invoices');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('try catch asserts before second goto', async ({ page }) => {
  await page.goto('/orders');
  try {
    await expect(page.getByRole('button', { name: 'Menu' })).toBeVisible();
  } catch {
    await expect(page.getByRole('navigation')).toBeVisible();
  }
  await page.goto('/invoices');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const array loop asserts before second goto', async ({ page }) => {
  await page.goto('/orders');
  for (const tab of TABS) {
    await expect(page.getByRole('tab', { name: tab })).toBeVisible();
  }
  await page.goto('/invoices');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline array loop asserts before second goto', async ({ page }) => {
  await page.goto('/orders');
  for (const tab of ['Open', 'Closed']) {
    await expect(page.getByRole('tab', { name: tab })).toBeVisible();
  }
  await page.goto('/invoices');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unchecked goto before branch', async ({ page, isMobile }) => {
  await page.goto('/orders');
  await page.goto('/invoices');
  if (isMobile) await expect(page.getByRole('button', { name: 'Menu' })).toBeVisible();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise all waiter first', async ({ page }) => {
  await Promise.all([page.waitForURL('**/login'), page.goto('/orders')]);
  await page.getByRole('button').click();
});

test('promise all waiter second', async ({ page }) => {
  await Promise.all([page.goto('/orders'), page.waitForURL('**/login')]);
  await page.getByRole('button').click();
});

test('promise all wait after goto', async ({ page }) => {
  await page.goto('/orders');
  await Promise.all([page.waitForURL('**/orders'), page.getByRole('button').click()]);
});

test('test step with page object fixture', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  await test.step('filter', async () => {
    await ordersPage.filter('open');
    await ordersPage.expectRows(2);
  });
});

test('page route inline callback twin', async ({ page }) => {
  await page.route('**/api/orders', (route) => route.fulfill({ status: 200 }));
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('helper error inside branch', async ({ page, isMobile }) => {
  await page.goto('/orders');
  await checkInBranch(page, isMobile);
});
