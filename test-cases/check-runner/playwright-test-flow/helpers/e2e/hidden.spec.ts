import { test, expect } from '@playwright/test';
import { spread, thrown, loopDefault, plainThrow, viaOpener, viaContextPages, viaPageEvent } from '../helpers/hidden';

test('arguments', async ({ page, context }) => {
  await spread(page);
});

test('thrown call', async ({ page, context }) => {
  await thrown(page);
});

test('default in a loop pattern', async ({ page, context }) => {
  await loopDefault(page);
});

test('plain throw', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await plainThrow(page);
  await page.getByRole('button').click();
});

test('page from opener', async ({ page, context }) => {
  await viaOpener(page);
});

test('context pages', async ({ page, context }) => {
  await viaContextPages(page);
});

test('page from a context event', async ({ page, context }) => {
  await viaPageEvent(page);
});
