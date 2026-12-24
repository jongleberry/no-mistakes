import { test } from '@playwright/test';
import { Menu } from '../pages/menu';

test('opens the home entry', async ({ page }) => {
  const menu = new Menu(page);
  menu.previous = '/before';
  await menu.openHome();
});
