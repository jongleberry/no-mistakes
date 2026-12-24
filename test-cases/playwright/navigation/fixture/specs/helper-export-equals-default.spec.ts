import { test } from '@playwright/test';
import admin from '../helpers/export-equals';

test('opens admin', async ({ page }) => {
  await admin.open(page);
});
