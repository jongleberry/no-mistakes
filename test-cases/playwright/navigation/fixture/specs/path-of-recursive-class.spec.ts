import { test } from '@playwright/test';
import { FolderPage } from '../pages/shared-pages';

test('opens a folder inside a folder', async ({ page }) => {
  await new FolderPage(page, '/folder').child().child().open();
});
