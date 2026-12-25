import { test } from '@playwright/test';
import { openReports } from '../helpers/navigation';

test('opens reports', async ({ page }) => {
  await openReports(page);
});
