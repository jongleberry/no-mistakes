import { test } from '@playwright/test';
import { importedId, maybeId } from './ids';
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

test('unknown alternatives', async ({ page }) => {
  await page.goto('/');
  const fallback = process.env.LARCH_ID || 'pw-direct';
  await page.getByTestId(fallback).click();
  await page.getByTestId(maybeId).click();
});
