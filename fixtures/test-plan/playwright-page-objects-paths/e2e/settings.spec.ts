import { test } from './support/test';

test('opens settings', async ({ app }) => {
  await app.settings.open();
});
