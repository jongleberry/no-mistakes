import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare function register(fn: (p: Page) => Promise<void>): Promise<void>;

test('popup event listener navigating on parameter', async ({ page }) => {
  page.on('popup', async (popup) => {
    await popup.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('popup event listener clicking on parameter', async ({ page }) => {
  page.on('popup', async (popup) => {
    await popup.getByRole('button').click();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('context page event listener navigating on parameter', async ({ context, page }) => {
  context.on('page', async (other) => {
    await other.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('context once page listener', async ({ context, page }) => {
  context.once('page', async (other) => {
    await other.getByRole('button').click();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback navigating on its own parameter', async ({ page }) => {
  await register(async (p) => {
    await p.goto('/admin');
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('route continue handler stays clean', async ({ page }) => {
  await page.route('**/api', async (route) => {
    await route.continue();
  });
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
