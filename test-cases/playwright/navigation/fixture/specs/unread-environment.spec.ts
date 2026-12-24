import { test } from '@playwright/test';
import { openPath } from '../helpers/navigation';

test('opens the configured page', async ({ page }) => {
  await openPath(page, process.env.START_PATH);
});
