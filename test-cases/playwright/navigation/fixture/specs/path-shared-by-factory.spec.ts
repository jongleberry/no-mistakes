import { test } from '@playwright/test';
import { pageAt } from '../pages/shared-pages';

test('opens the guide', async ({ page }) => {
  const pages = { guide: pageAt(page, '/guide'), tour: pageAt(page, '/tour') };
  await pages.guide.open();
});
