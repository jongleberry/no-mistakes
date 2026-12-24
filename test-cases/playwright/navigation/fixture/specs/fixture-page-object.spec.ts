import { test } from '../fixtures/test';

test('opens settings', async ({ settingsPage }) => {
  await settingsPage.open();
});
