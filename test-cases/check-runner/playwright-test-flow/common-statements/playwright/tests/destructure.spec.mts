import { expect, test } from '@playwright/test';

test('destructure', async ({ page }) => {
  const [a, b] = ['/a', '/b'];
  await page.goto(a);
  await expect(page.locator('h1')).toBeVisible();
  await page.goto(b);
  await expect(page.locator('h1')).toBeVisible();
});

test('destructure object', async ({ page }) => {
  const { first, second } = { first: '/a', second: '/b' };
  await page.goto(first);
  await expect(page.locator('h1')).toBeVisible();
  await page.goto(second);
  await expect(page.locator('h1')).toBeVisible();
});
