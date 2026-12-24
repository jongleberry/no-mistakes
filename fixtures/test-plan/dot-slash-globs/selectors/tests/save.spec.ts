import { test } from '@playwright/test';

test('saves', async ({ page }) => {
  await page.getByTestId('save-button').click();
});
