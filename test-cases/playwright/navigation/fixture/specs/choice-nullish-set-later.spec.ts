import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens the first and the next page', async ({ page }) => {
  const tabs = new TabPage(page);
  await tabs.openCurrent();
  tabs.use('/next');
  await tabs.openCurrent();
});
