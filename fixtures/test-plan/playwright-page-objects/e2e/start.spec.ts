import { expect, test } from '@playwright/test';
import { openPath } from './support/navigation';

test('opens the start page', async ({ page }) => {
  await openPath(page, process.env.START_PATH!);
  await expect(page.getByRole('heading')).toBeVisible();
});
