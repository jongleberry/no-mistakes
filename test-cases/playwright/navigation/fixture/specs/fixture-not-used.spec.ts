import { test } from '../fixtures/test';

test('shows nothing', async ({ page }) => {
  await page.getByRole('list').click();
});
