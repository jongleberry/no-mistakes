import { test } from '../fixtures/signed-in';

test('opens the account', async ({ accountPage }) => {
  await accountPage.open();
});
