import { expect, test } from '@playwright/test';
import { openReports } from './support/navigation';

test('opens reports', async ({ page }) => {
  await openReports(page);
  await expect(page.getByRole('heading')).toHaveText('Reports');
});
