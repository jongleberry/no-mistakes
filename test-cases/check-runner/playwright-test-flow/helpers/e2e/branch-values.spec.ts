import { test, expect } from '@playwright/test';
import { dialogState } from '../helpers/branch-values';

test('different strings from branches', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await dialogState(page);
  await page.getByRole('button').click();
});

test('unknown target from a branch value', async ({ page, context }) => {
  await page.goto(await dialogState(page));
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
