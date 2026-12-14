import { test } from '@playwright/test';

test('setup auth', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Save' }).click();
});
