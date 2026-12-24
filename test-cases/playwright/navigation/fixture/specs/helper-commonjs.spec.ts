import { test } from '@playwright/test';

const { openLegacy } = require('../helpers/commonjs');

test('opens the legacy page', async ({ page }) => {
  await openLegacy(page);
});
