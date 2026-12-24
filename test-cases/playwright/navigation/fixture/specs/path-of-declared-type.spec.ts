import { test } from '@playwright/test';
import { loadPages } from 'page-registry';
import { DocumentPage } from '../pages/path-pages';

test('opens a registered page', async ({ page }) => {
  const created = new DocumentPage(page, '/registered');
  const registered: DocumentPage = loadPages(created).first;
  await registered.open();
});
