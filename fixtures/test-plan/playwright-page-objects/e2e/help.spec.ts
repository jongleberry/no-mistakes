import { expect, test } from '@playwright/test';

const URL = '/help';

test('opens help', async ({ page }) => {
  await page.goto(URL);
  await expect(page.getByRole('heading')).toHaveText('Help');
});
