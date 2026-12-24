import { test } from '../fixtures/automatic';

test('keeps the consent', async ({ page }) => {
  await page.getByRole('dialog').click();
});
