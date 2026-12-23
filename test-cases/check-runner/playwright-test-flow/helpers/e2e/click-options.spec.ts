import { test, expect } from '@playwright/test';
import { clickWith, submit, submitThrough, submitTrial } from '../helpers/click';

test('forced click', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await clickWith(page, { force: true });
});

test('click with a timeout', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await clickWith(page, { timeout: 5000 });
});

test('trial click is no action', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await clickWith(page, { trial: true });
});

test('omitted options', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await submit(page);
});

test('omitted options passed on', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await submitThrough(page);
});

test('omitted trial property', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await submitTrial(page, {});
});

test('unreadable options', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await submit(page, process.env.OPTIONS);
});
