import { expect } from '@playwright/test';

export async function openChecked(page, url) {
  await page.goto(url);
  await expect(page.locator('h1')).toBeVisible();
}

export async function signIn(page) {
  await openChecked(page, '/login');
  await page.getByRole('button').click();
}
