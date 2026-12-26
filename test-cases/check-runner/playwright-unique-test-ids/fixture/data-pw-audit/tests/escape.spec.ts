import { test } from '@playwright/test';
import current, { branches, twin } from './birch';

test('escaped write', async ({ page }) => {
  await page.goto('/');
  const alias = branches;
  alias.open = 'pw-imported';
  await page.getByTestId(current.open).click();
  await page.getByTestId(twin.open).click();
});
