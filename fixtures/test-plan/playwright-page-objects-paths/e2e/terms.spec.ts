import { test } from './support/test';

test('opens the terms', async ({ app }) => {
  await app.terms.open();
});
