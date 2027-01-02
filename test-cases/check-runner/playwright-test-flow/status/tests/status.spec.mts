import { expect, test } from './fixture.mts';

test('confirmed', async ({ page: tab }) => {
  const reply = await tab.goto('/garden');
  expect(reply?.status()).toBe(200);
  await expect(tab.locator('main')).toBeVisible();
  await tab.locator('button').click();
});

test('status alone', async ({ page }) => {
  const reply = await page.goto('/garden');
  expect(reply?.status()).toBe(200);
});
