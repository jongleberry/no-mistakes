import { test } from './support/test';

test('opens billing', async ({ settingsPage }) => {
  await settingsPage.openBilling();
});
