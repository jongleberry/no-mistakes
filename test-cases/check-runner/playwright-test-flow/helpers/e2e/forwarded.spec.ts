import { test, expect } from '@playwright/test';
import { forwardUrl, forwardThroughShelf, forwardTrial } from '../helpers/forwarded';

test('omitted url takes the default', async ({ page }) => {
  await forwardUrl(page);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('passed url replaces the default', async ({ page }) => {
  await forwardUrl(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('omitted url through a page object', async ({ page }) => {
  await forwardThroughShelf(page);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('passed url through a page object', async ({ page }) => {
  await forwardThroughShelf(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('omitted trial takes the default', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await forwardTrial(page);
});

test('passed trial false clicks', async ({ page }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await forwardTrial(page, false);
});
