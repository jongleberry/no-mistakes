import { expect } from '@playwright/test';
import { test } from '../support';
import { expectHeading, press, dismissBanner, closeToast, waitIfAsked, log, heading } from '../helpers/passive';

test('assertion helper', async ({ page }) => {
  await page.goto('/a');
  await expectHeading(page, 'A');
  await page.getByRole('button').click();
});

test('locator passed to a helper', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await press(page.getByRole('button'));
});

test('conditional action beside a definite one', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await dismissBanner(page);
  await closeToast(page);
  await page.getByRole('button').click();
});

test('only a conditional action', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await dismissBanner(page);
});

test('conditional wait after a navigation', async ({ page }) => {
  await page.goto('/a');
  await waitIfAsked(page, true);
  await page.getByRole('button').click();
});

test('conditional wait after an assertion', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await waitIfAsked(page, true);
  await page.getByRole('button').click();
});

test('helper that only reads', async ({ page }) => {
  await log(page);
  await page.getByRole('button').click();
});

test('returned locator', async ({ page }) => {
  await page.goto('/a');
  await expect(heading(page)).toBeVisible();
  await page.getByRole('button').click();
});
