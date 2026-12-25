import { test } from '@playwright/test';

const { openAlpha } = require('../helpers/commonjs-unsorted');

test('opens alpha', async ({ page }) => {
  await openAlpha(page);
});
