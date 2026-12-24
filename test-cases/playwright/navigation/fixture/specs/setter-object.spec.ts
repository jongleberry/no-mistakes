import { test } from '@playwright/test';
import { area } from '../pages/setter-pages';

test('opens an area', async ({ page }) => {
  area.current = 'east';
  await area.open(page);
});
