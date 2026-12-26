import { test } from '@playwright/test';
import * as maps from './birch';
import current, { branches, twin } from './birch';

test('namespace write', async ({ page }) => {
  await page.goto('/');
  maps.branches.open = 'pw-imported';
  await page.getByTestId(branches.open).click();
  await page.getByTestId(current.open).click();
  await page.getByTestId(twin.open).click();
});
