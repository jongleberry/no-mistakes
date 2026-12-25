import { test } from '@playwright/test';
import admin = require('../helpers/export-equals');

test('opens users', async ({ page }) => {
  await admin.openUsers(page);
});
