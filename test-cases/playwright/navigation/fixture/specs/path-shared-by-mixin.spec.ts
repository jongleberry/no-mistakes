import { test } from '@playwright/test';
import { GuidePage, TourPage } from '../pages/shared-pages';

test('opens the guide', async ({ page }) => {
  const pages = { guide: new GuidePage(page), tour: new TourPage(page) };
  await pages.guide.open();
});
