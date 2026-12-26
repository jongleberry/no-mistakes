import { test } from '@playwright/test';

test('redirect', async ({ page }) => {
  await page.goto('/past');
});

test('rewrite', async ({ page }) => {
  await page.goto('/grove?view=map');
  await page.getByText('Larch').click();
});

test('public asset', async ({ page }) => {
  await page.goto('/help');
  await page.goto('/archive');
  await page.goto('/manual');
});
