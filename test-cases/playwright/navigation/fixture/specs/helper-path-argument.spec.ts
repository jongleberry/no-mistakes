import { test } from '@playwright/test';
import { openPath } from '../helpers/navigation';

test('opens a path', async ({ page }) => {
  await openPath(page, '/status');
});
