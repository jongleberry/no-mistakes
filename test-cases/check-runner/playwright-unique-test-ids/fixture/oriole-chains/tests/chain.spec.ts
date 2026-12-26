import { test } from '@playwright/test';
import { rowId, saveId } from '../web/app/ids';

test('literal first', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('row').getByTestId(saveId).click();
});

test('literal last', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId(rowId).getByTestId('save').click();
});

test('two constants', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId(rowId).getByTestId(saveId).click();
});

test('two literals', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('row').getByTestId('save').click();
});

test('loop of', async ({ page }) => {
  const ids = { save: 'save' };
  for (ids.save of ['other']) {}
  await page.goto('/');
  await page.getByTestId('row').getByTestId(ids.save).click();
});

test('loop in', async ({ page }) => {
  const ids = { save: 'save' };
  for (ids.save in { other: true }) {}
  await page.goto('/');
  await page.getByTestId('row').getByTestId(ids.save).click();
});

test('loop reads', async ({ page }) => {
  const ids = { save: 'save' };
  for (const letter of ids.save) void letter;
  await page.goto('/');
  await page.getByTestId('row').getByTestId(ids.save).click();
});
