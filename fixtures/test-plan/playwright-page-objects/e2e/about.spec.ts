import { expect, test } from '@playwright/test';

test('opens about', async ({ page }) => {
  await page.goto('/about');
  await expect(page.getByRole('heading')).toHaveText('About');
});
