import { test } from '@playwright/test';

test('save', async ({ page }) => {
  await page.getByTestId('save-btn').click();
});
