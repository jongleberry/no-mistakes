import { expect, test } from '../fixtures.mts';
import { checkInBranch, clickAll, clickRows, openFirst, openMenu } from '../helpers/branch.mts';

const TABS = ['Open', 'Closed'];
const NAMES = ['Alpha', 'Beta'];
const COLUMNS = [
  { label: 'Total', toggle: true },
  { label: 'Status', toggle: false },
];

declare function log(value: unknown): void;
declare function seed(items: unknown[]): Promise<void>;
declare class OrdersPage {
  constructor(page: unknown);
  openMenu(): Promise<void>;
  filter(status: string): Promise<void>;
  expectRows(count: number): Promise<void>;
}

let orders: OrdersPage;
let startedAt: Date;

test.beforeEach(async ({ page }) => {
  orders = new OrdersPage(page);
  startedAt = new Date();
});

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

test('shows every column', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('table')).toBeVisible();
  for (const column of COLUMNS) {
    if (column.toggle) await page.getByLabel(column.label).check();
  }
});

test('else if action on project', async ({ page }, testInfo) => {
  await page.goto('/orders');
  if (testInfo.project.name === 'desktop') {
    await expect(page.getByRole('navigation')).toBeVisible();
  } else if (testInfo.project.name === 'phone') {
    await page.getByRole('button', { name: 'Menu' }).click();
  }
});

test('try catch click inside loop', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  for (const name of NAMES) {
    try {
      await page.getByRole('button', { name }).click();
    } catch {
      log(name);
    }
  }
});

test('conditional helper that may click', async ({ page, isMobile }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  if (isMobile) await openMenu(page);
});

test('conditional rest helper with loop click', async ({ page }, testInfo) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  if (testInfo.project.name === 'phone') await clickAll(page, 'Menu', 'Archive');
});

test('filters by each status on custom fixture', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  for (const status of ['open', 'closed']) {
    await ordersPage.filter(status);
    await ordersPage.expectRows(2);
  }
});

test('destructured locator from custom fixture', async ({ page, ordersPage }) => {
  await Promise.all([page.waitForResponse('**/api'), page.goto('/orders')]);
  const { rows } = ordersPage;
  await expect(rows).toHaveCount(3);
  await page.getByRole('button').click();
});

test('hook page object with condition', async ({ page, isMobile }) => {
  await page.goto('/orders');
  if (isMobile) await orders.openMenu();
  await orders.filter('open');
  await orders.expectRows(2);
});

test('reads plain data from custom fixture', async ({ page, order }) => {
  await page.goto(`/orders/${order.id}`);
  await expect(page.getByRole('heading')).toBeVisible();
  if (order.paid) {
    log(order.id);
  }
  await page.getByRole('row', { name: order.name }).click();
  for (const item of order.items) {
    log(item);
  }
  switch (order.status) {
    case 'open':
      log('open');
      break;
    default:
      log('other');
      break;
  }
});

test('opaque call followed by real page assertion stays clean', async ({ page, api }) => {
  await page.goto('/orders');
  await api.seed();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-page new Date in beforeEach stays clean', async ({ page }) => {
  await page.goto('/orders');
  log({ at: startedAt });
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('builtin playwright fixture stays clean', async ({ page, playwright }) => {
  await playwright.request.newContext();
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('direct function fixture call is incomplete', async ({ page, login }) => {
  await page.goto('/orders');
  await login();
});

test('destructured custom fixture function call is incomplete', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  const { open } = ordersPage;
  await open();
});

test('helper destructuring custom fixture param is incomplete', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await openFirst(page, ordersPage);
});

test('custom fixture wrapped in array arg is incomplete', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await seed([ordersPage]);
});

test('for of over locator all is incomplete', async ({ page }) => {
  await page.goto('/orders');
  const rows = await page.getByRole('row').all();
  for (const row of rows) {
    await row.click();
  }
});

test('for of over fixture property is incomplete', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  for (const row of ordersPage.rows) {
    await row.click();
  }
});

test('for of over single fixture array is incomplete', async ({ page, ordersPage }) => {
  await page.goto('/orders');
  for (const po of [ordersPage]) {
    await po.open();
  }
});

test('helper for of over rows is incomplete', async ({ page }) => {
  await page.goto('/orders');
  const rows = await page.getByRole('row').all();
  await clickRows(page, rows);
});

test('thrown fixture caught in catch is incomplete', async ({ page }) => {
  await page.goto('/orders');
  try {
    throw page;
  } catch (caught: any) {
    await caught.getByRole('button').click();
  }
});

test('custom data fixture filter and first inside object or array stays clean', async ({
  page,
  users,
}) => {
  await page.goto('/orders');
  log({ ids: users.filter((u: any) => u.active) });
  log([users.first()]);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
