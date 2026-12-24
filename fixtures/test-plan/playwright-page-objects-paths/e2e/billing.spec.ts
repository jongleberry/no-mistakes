import { test } from './support/test';

test('opens billing', async ({ app }) => {
  await app.billing.open();
});
