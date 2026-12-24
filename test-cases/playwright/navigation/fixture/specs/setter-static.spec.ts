import { test } from '@playwright/test';
import { Region } from '../pages/setter-pages';

test('opens a region', async ({ page }) => {
  Region.current = 'north';
  await Region.open(page);
});
