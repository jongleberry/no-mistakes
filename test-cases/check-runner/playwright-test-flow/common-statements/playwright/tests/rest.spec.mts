import { expect, test } from '@playwright/test';
import { rest, restWithPage } from '../helpers/nav.mts';

test('rest', async ({ page }) => {
  await rest(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await rest(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
});

test('rest with page', async ({ page }) => {
  await restWithPage(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await restWithPage(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
});
