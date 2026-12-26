import { test } from '@playwright/test';
import * as maps from './birch';
import { branches, twin } from './birch';

test('namespace escape', async ({ page }) => {
  await page.goto('/');
  const alias = maps['default'];
  alias.open = 'pw-imported';
  await page.getByTestId(branches.open).click();
  await page.getByTestId(twin.open).click();
});
