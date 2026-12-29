import { test } from '@playwright/test';
import '../read';

test('opens start', async ({ page }) => {
  await page.goto('/start');
});
