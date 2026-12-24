import type { Page } from '@playwright/test';

export async function openHome(page: Page {
  await page.goto('/home');
}
