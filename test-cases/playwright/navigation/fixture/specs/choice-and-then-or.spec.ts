import { test } from '@playwright/test';

const isAdmin = Boolean(process.env.ADMIN);

test('opens the start page of the role', async ({ page }) => {
  await page.goto((isAdmin && '/admin') || '/home');
});
