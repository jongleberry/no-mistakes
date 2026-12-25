import { test } from '@playwright/test';
import openDashboard from '../helpers/navigation';

test.describe('dashboard', () => {
  test.beforeEach(async ({ page }) => openDashboard(page));

  test('opens', async ({ page }) => {
    await page.reload();
  });
});
