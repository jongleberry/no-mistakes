import { test } from '@playwright/test';
import { sail } from '../helpers/sail';

test('light the lantern', async ({ page }) => {
  await sail(page);
});
