import { expect, test } from '@playwright/test';
import { rest, restIndexed } from '../helpers/nav.mts';

declare const unknownArgs: [string];

test('never-written let declaration', async ({ page }) => {
  let url = '/a';
  await page.goto(url);
  await expect(page.locator('h1')).toBeVisible();
});

test('computed member', async ({ page }) => {
  const action = 'goto';
  await page[action]('/a');
});

test('rest destructuring', async ({ page }) => {
  const [first, ...tail] = ['/a', '/b'];
  await page.goto(first);
  await expect(page.locator('h1')).toBeVisible();
  void tail;
});

test('callback capturing page', async ({ page }) => {
  await page.route('**/x', async (route) => {
    await page.goto('/evil');
    await route.continue();
  });
  await page.goto('/a');
  await expect(page.locator('h1')).toBeVisible();
});

test('rest helper indexed', async ({ page }) => {
  await restIndexed(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
});

test('unknown spread', async ({ page }) => {
  await rest(page, ...unknownArgs);
  await expect(page.locator('h1')).toBeVisible();
});

test('unknown spread on page method', async ({ page }) => {
  await page.goto(...unknownArgs);
});
