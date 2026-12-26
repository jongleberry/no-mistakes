import { test } from '@playwright/test';
import { importedId } from './ids';
test('pw selectors', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('pw-direct').click();
  await page.getByTestId(importedId).click();
});

test('shadowed binding', async ({ page }) => {
  await page.goto('/');
  const importedId = 'pw-direct';
  await page.getByTestId(importedId).click();
});

let id = importedId;
test('written binding', async ({ page }) => {
  await page.goto('/');
  if (page.url().includes('roost')) id = 'pw-direct';
  await page.getByTestId(id).click();
});
