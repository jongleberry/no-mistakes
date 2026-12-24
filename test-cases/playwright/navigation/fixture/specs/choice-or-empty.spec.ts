import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens the default tab', async ({ page }) => {
  await new TabPage(page).open();
});
