import { test } from '@playwright/test';
import { visitAll } from '../helpers/steps';

test('visits each page', async ({ page }) => {
  await visitAll(page, '/one', '/two');
});
