import { expect, test } from '@playwright/test';

test('renders save button', async ({ page }) => {
  await expect(page.getByTestId('save')).toBeVisible();
});
