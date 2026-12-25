import { expect, test } from '@playwright/test';
import { plain } from '../helpers/nav.mts';

test('plain', async ({ page }) => {
  await plain(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await plain(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
});
