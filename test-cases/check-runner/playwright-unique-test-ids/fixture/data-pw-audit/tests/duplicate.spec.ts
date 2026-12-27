import { test } from '@playwright/test';
import { branches as controls, branches as buttons, twin } from './birch';

function customize(ids: { open: string }) {
  ids.open = 'pw-imported';
}

test('duplicate import escape', async ({ page }) => {
  await page.goto('/');
  customize(controls);
  await page.getByTestId(buttons.open).click();
  await page.getByTestId(twin.open).click();
});
