import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens one tab', async ({ page }) => {
  await new TabPage(page).open('billing');
});
