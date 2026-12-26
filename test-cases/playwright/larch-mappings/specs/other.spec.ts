import { test } from '@playwright/test';

test('unrelated app', async ({ page }) => {
  await page.goto('/other');
});

test('existing static page', async ({ page }) => {
  await page.goto('/list');
});

test('unmapped dynamic page', async ({ page }) => {
  await page.goto('/notes/6');
});
