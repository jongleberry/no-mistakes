import { test } from '@playwright/test';
import { used } from './barrel';

test('b', async ({ page }) => {
  await used(page);
});
