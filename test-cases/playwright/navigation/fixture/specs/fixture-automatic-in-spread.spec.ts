import { test } from '../fixtures/spread';

test('keeps the consent', async ({ page }) => {
  await page.getByRole('dialog').click();
});
