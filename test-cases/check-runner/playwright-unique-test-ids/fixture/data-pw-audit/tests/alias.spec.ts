import { test } from '@playwright/test';
import current, { branches as live, twin } from './birch';
import { branches as duplicate } from './birch';

test('named write', async ({ page }) => {
  await page.goto('/');
  live.open = 'pw-imported';
  await page.getByTestId(current.open).click();
  await page.getByTestId(duplicate.open).click();
  await page.getByTestId(twin.open).click();
});
