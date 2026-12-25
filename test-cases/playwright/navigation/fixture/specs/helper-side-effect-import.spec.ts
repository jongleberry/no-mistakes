import { test } from '@playwright/test';
import '../helpers/consent';

test('starts after the consent', async ({ page }) => {
  await page.reload();
});
