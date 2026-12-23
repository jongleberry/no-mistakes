import { test, expect } from '@playwright/test';
import { open } from '../helpers/nav';
import { openChecked, signIn } from '../helpers/checked';

test('helper asserts its destination', async ({ page }) => {
  await openChecked(page, '/a');
  await page.getByRole('button').click();
});

test('helper asserts and acts', async ({ page }) => {
  await signIn(page);
});

test('navigation without an assertion', async ({ page }) => {
  await open(page, '/a');
  await page.getByRole('button').click();
});

test('assertion after it', async ({ page }) => {
  await open(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('navigation without an action', async ({ page }) => {
  await open(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
});

test('action after it', async ({ page }) => {
  await open(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
