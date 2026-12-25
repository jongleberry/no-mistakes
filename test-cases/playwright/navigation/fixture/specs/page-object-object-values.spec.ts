import { test } from '@playwright/test';
import { Menu } from '../pages/menu';

test('opens every entry', async ({ page }) => {
  await new Menu(page).openAll();
});
