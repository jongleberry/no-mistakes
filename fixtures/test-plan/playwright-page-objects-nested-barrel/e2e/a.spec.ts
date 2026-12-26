import { test } from '@playwright/test';
import { used } from './barrel';

test('a', async ({ page }) => {
  await used(page);
});
