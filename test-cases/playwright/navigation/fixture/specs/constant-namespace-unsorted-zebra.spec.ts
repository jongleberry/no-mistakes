import { test } from '@playwright/test';
import { UnsortedRoutes } from '../helpers/namespace-unsorted';

test('opens namespace zebra', async ({ page }) => {
  await page.goto(UnsortedRoutes.zebra);
});
