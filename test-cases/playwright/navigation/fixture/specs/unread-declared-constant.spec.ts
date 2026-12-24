import { test } from '@playwright/test';

declare const HOME: string;

test('opens home', async ({ page }) => {
  await page.goto(HOME);
});
