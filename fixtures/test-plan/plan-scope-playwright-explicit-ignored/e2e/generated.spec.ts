import { expect, test } from '@playwright/test';

test('renders generated save button', async ({ page }) => {
  await expect(page.getByTestId('generated-save')).toBeVisible();
});
