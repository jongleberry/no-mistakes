import { test } from '@playwright/test';
import { Area } from '../constants/routes';

test('opens search', async ({ page }) => {
  await page.goto(Area.Search);
});
