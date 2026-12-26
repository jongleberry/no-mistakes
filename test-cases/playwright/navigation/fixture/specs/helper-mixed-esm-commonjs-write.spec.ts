import { test } from '@playwright/test';

const { alphaUrl } = require('../helpers/mixed-esm-commonjs');

test('opens mixed alpha', async ({ page }) => {
  await page.goto(alphaUrl);
});
