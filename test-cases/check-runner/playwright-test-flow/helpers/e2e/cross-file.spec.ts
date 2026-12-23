import { test, expect } from '@playwright/test';
import { readUrl } from '../helpers/cross-file';

test('navigation before a helper that only reads', async ({ page, context }) => {
  await page.goto('/a');
  await readUrl(page);
});

test('clean twin', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
  await readUrl(page);
});
