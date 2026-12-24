import { expect, test } from '@playwright/test';
import { openReports } from '../helpers/navigation';

test('opens nothing', async ({ page }) => {
  expect(typeof openReports).toBe('function');
});
