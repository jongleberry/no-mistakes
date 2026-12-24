import { test } from '@playwright/test';
import { openPath } from '../helpers/navigation';

test('opens the default path', async ({ page }) => {
  await openPath(page);
});
