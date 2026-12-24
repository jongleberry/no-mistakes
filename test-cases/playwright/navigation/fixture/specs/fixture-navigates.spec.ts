import { test } from '../fixtures/test';

test('shows the inbox', async ({ page, openedInbox }) => {
  await page.getByRole('list').click();
});
