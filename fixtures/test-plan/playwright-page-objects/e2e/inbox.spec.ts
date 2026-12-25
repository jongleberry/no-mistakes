import { test } from './support/test';

test('shows the inbox', async ({ page, inbox }) => {
  await page.getByRole('heading').click();
});
