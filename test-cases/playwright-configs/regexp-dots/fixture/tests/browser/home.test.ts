import { test } from '@playwright/test';

test('save', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('save').click();
});
