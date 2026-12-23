import { test, expect } from '@playwright/test';
import { openFallback, openItem, openOrders } from '../helpers/options';
import { open } from '../helpers/nav';

test('parameter default', async ({ page }) => {
  await openFallback(page);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('parameter default clean twin', async ({ page }) => {
  await openFallback(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('template in the helper', async ({ page }) => {
  await openItem(page, '7');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('constant in the helper file', async ({ page }) => {
  await openOrders(page);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('template from the test', async ({ page }) => {
  const id = '7';
  await open(page, `/items/${id}`);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('unknown target', async ({ page }) => {
  await open(page, process.env.HOME);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('const options object', async ({ page }) => {
  const options = { url: '/a' };
  await open(page, options.url);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
