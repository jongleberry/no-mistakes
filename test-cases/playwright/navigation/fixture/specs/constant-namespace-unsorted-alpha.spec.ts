import { test } from '@playwright/test';
import { UnsortedRoutes } from '../helpers/namespace-unsorted';

test('opens namespace alpha', async ({ page }) => {
  await page.goto(UnsortedRoutes.alpha);
});
