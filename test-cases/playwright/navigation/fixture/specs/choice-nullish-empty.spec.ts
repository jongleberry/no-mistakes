import { test } from '@playwright/test';
import { TabPage } from '../pages/choice-pages';

test('opens the docs', async ({ page }) => {
  await new TabPage(page).openTopic();
});
