import { test } from '@playwright/test';

const preview = process.env.PREVIEW;

test('opens the preview or the home page', async ({ page }) => {
  await page.goto((preview && '/preview') ?? '/home');
});
