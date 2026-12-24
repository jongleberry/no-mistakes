import { test } from '@playwright/test';

test('opens reports', async ({ page }) => {
  const { openReports } = await import('../helpers/navigation');
  await openReports(page);
});
