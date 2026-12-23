import { test, expect } from '@playwright/test';
import { openOneOf, openEach, openMaybe, openInTry, openBySwitch, openInNewPage } from '../helpers/flow';

test('navigation inside a condition', async ({ page }) => {
  await openOneOf(page, true);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('navigation inside a loop', async ({ page }) => {
  await openEach(page, ['/a', '/b']);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('navigation inside a try', async ({ page }) => {
  await openInTry(page);
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('navigation inside a switch', async ({ page }) => {
  await openBySwitch(page, 'a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('navigation on a new page', async ({ page }) => {
  await openInNewPage(page.context(), '/tab?x=1');
  await page.getByRole('button').click();
});

test('navigation after an early return', async ({ page }) => {
  await openMaybe(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
