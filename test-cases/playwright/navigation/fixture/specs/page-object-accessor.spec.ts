import { test } from '@playwright/test';
import { Menu } from '../pages/menu';

test('opens the current entry', async ({ page }) => {
  await new Menu(page).openCurrent();
});
