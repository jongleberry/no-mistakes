import { test } from '@playwright/test';
import { visitMarket } from './visits';

test('market alias', async ({ page }) => {
  await visitMarket(page);
});
