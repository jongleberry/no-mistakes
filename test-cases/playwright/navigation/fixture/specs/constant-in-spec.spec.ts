import { test } from '@playwright/test';

const URL = '/about';

test('opens about', async ({ page }) => {
  await page.goto(URL);
});
