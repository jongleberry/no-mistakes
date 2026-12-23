import { test, expect } from '@playwright/test';
import { openBoth, visitAll, visitContext, visitKeys, visitFrom, seeAll, clickTimes } from '../helpers/loops';

test('loop over the pages', async ({ page, context }) => {
  const other = await context.newPage();
  await openBoth(page, other);
});

test('array parameter', async ({ page, context }) => {
  await visitAll([page]);
});

test('loop over the context pages', async ({ page, context }) => {
  await visitContext(context);
});

test('for in over options', async ({ page, context }) => {
  await visitKeys({ page });
});

test('for initializer', async ({ page, context }) => {
  await visitFrom(page);
});

test('clean twin over names', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await seeAll(page, ['A', 'B']);
  await page.getByRole('button').click();
});

test('clean twin with a counter', async ({ page, context }) => {
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
  await clickTimes(page);
  await page.getByRole('button').click();
});
