import { test } from '@playwright/test';

test('save button', async ({ page }) => {
  await page.getByTestId('save-btn').click();
});
