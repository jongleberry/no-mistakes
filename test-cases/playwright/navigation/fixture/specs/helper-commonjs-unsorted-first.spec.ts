import { test } from '@playwright/test';

const { openZebra } = require('../helpers/commonjs-unsorted');

test('opens zebra', async ({ page }) => {
  await openZebra(page);
});
