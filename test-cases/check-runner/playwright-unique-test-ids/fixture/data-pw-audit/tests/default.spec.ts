import { test } from '@playwright/test';
import current from './birch';
import { branches, twin } from './birch';

test('default write', async ({ page }) => {
  await page.goto('/');
  current.open = 'pw-imported';
  await page.getByTestId(branches.open).click();
  await page.getByTestId(twin.open).click();
});
