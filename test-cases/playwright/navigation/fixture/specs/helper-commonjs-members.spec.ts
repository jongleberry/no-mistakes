import { test } from '@playwright/test';

const { openTrash } = require('../helpers/commonjs-members');

test('opens the trash', async ({ page }) => {
  await openTrash(page);
});
