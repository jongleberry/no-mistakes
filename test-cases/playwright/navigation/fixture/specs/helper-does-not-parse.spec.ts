import { test } from '@playwright/test';
import { openBroken } from '../helpers/broken';

test('opens a page', async ({ page }) => {
  await openBroken(page);
});
