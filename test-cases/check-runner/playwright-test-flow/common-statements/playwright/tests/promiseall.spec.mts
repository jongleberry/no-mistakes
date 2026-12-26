import { expect, test } from '@playwright/test';

test('promiseall', async ({ page }) => {
  await page.goto('/a');
  const [r] = await Promise.all([
    page.waitForResponse('**/x'),
    page.getByRole('button').click(),
  ]);
  expect(r.ok()).toBe(true);
  await page.goto('/b');
  await expect(page.locator('h1')).toBeVisible();
});

test('popup via promiseall', async ({ page }) => {
  const [popup] = await Promise.all([
    page.waitForEvent('popup'),
    page.getByRole('button').click(),
  ]);
  await popup.goto('/a');
  await expect(popup.locator('h1')).toBeVisible();
  await popup.goto('/b');
  await expect(popup.locator('h1')).toBeVisible();
});
