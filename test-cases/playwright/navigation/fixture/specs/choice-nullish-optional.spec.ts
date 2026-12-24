import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens with and without options', async ({ page }) => {
  const tabs = new TabPage(page);
  await tabs.openOption({ path: '/chosen' });
  await tabs.openOption();
});
