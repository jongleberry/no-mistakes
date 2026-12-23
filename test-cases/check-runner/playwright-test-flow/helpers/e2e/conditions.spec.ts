import { test, expect } from '@playwright/test';
import { viaNamespace, viaNewObject, viaLocalObject, viaLocator } from '../helpers/conditions';

test('condition through a namespace', async ({ page, context }) => {
  await viaNamespace(page);
});

test('condition through a new object', async ({ page, context }) => {
  await viaNewObject(page);
});

test('condition through a local object', async ({ page, context }) => {
  await viaLocalObject(page);
});

test('condition on a locator', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await viaLocator(page);
  await page.getByRole('button').click();
});
