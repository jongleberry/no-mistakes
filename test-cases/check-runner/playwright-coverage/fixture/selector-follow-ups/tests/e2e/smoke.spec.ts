import { test } from '@playwright/test';

test('smoke', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('row-maybe').click();
});
