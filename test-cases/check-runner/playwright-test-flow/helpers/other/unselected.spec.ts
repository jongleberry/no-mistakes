import { test } from '@playwright/test';
import { open } from '../helpers/nav';

test('a project the rule does not select', async ({ page }) => {
  await open(page, '/a?x=1');
  await open(page, '/b');
});
