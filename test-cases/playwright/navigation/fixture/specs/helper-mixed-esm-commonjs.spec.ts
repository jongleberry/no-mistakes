import { test } from '@playwright/test';
import { zebraUrl } from '../helpers/mixed-esm-commonjs';

test('opens mixed zebra', async ({ page }) => {
  await page.goto(zebraUrl);
});
