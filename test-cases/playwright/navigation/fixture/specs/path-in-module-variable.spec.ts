import { test } from '@playwright/test';
import { CurrentPage, openCurrent } from '../pages/shared-pages';

test('opens the current page', async ({ page }) => {
  new CurrentPage(page, '/current');
  await openCurrent(page);
});
