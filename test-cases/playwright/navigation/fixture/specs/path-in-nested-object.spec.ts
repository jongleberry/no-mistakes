import { test } from '@playwright/test';
import { Workspace } from '../pages/path-pages';

test('starts at the invites', async ({ page }) => {
  await new Workspace(page).invites.navigator.go();
});
