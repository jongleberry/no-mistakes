import { test as base } from '@playwright/test';
import { options } from '../options';
import '../side';

const test = base.extend(options);
test('side effect', async ({ page }) => {
  await page.goto('tools');
});
