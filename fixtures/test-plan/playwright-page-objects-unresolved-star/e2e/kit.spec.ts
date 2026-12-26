import { test } from '@playwright/test';
import { url, P } from './kit/index';

test('kit', async ({ page }) => {
  await new P(page).open(url || '/kit');
});
