import { test } from '@playwright/test';
import { openHome } from './support/unfinished';

test('opens home', async ({ page }) => {
  await openHome(page);
});
