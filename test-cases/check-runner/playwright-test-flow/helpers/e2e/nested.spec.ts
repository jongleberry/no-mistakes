import { test, expect } from '@playwright/test';

test.describe('suite', () => {
  async function local(page) {
    await page.goto('/nested');
  }

  test('helper declared in a suite', async ({ page }) => {
    await local(page);
  });
});
