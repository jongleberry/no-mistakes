import { test, expect } from '@playwright/test';

test('save', async ({ page }) => {
  await page.goto('/');
  // no-mistakes-disable-next-line playwright-prefer-test-id-locators: legacy text locator
  await expect(page.getByText('Save')).toBeVisible();
});
