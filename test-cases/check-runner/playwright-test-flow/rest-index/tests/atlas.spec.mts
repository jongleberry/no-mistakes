import { test } from '@playwright/test';
import { explore, shifted, uncertain } from './atlas.mts';

test('compare coastlines', async ({ page }) => {
  await explore(page, '/inlet');
  await explore(page, '/delta');
});

test('reordered arguments', async ({ page }) => {
  await shifted(page, '/reef');
});

test('runtime selection', async ({ page }, info) => {
  await uncertain(info.retry, page, '/bay');
});
