import { test, expect } from '@playwright/test';
import { clickWith } from '../helpers/click';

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
