import { test } from '@playwright/test';
import { Workspace } from '../pages/path-pages';

test('opens the terms', async ({ page }) => {
  await new Workspace(page).terms.openLater();
});
