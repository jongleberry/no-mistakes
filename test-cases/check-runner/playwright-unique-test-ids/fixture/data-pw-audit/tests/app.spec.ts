import { test } from '@playwright/test';
import defaultIds, { fixed, importedId, maybeId, mutable, renamed } from './ids';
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

test('member writes', async ({ page }) => {
  await page.goto('/');
  mutable.open = 'pw-direct';
  await page.getByTestId(mutable.open).click();
  await page.getByTestId(fixed.open).click();
  const ids = { open: 'pw-imported' };
  const alias = ids;
  alias.open = 'pw-direct';
  await page.getByTestId(ids.open).click();
  await page.getByTestId(renamed.open).click();
  const actions = { open: 'pw-imported', reset() { this.open = 'pw-direct'; } };
  actions.reset();
  await page.getByTestId(actions.open).click();
  await page.getByTestId(defaultIds.open).click();
  const switches = { open: 'pw-imported', get reset() { this.open = 'pw-direct'; return true; } };
  void switches.reset;
  await page.getByTestId(switches.open).click();
});
