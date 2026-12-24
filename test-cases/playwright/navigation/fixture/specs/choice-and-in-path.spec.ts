import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens the help', async ({ page }) => {
  await new TabPage(page).openSection();
});
