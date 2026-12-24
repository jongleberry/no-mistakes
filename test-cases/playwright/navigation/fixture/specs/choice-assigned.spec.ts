import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens the page it remembers', async ({ page }) => {
  const tabs = new TabPage(page);
  tabs.use('/used');
  await tabs.openRemembered();
});
