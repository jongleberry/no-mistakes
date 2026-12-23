import { test, expect } from '@playwright/test';
async function local(page, url) {
  await page.goto(url);
}

test('two navigations', async ({ page }) => {
  await local(page, '/a?x=1');
  await expect(page.locator('h1')).toBeVisible();
  await local(page, '/b');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('clean twin', async ({ page }) => {
  await local(page, '/a');
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});
