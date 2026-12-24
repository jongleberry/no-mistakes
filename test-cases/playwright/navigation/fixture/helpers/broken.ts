import type { Page } from '@playwright/test';

export async function openBroken(page: Page {
  await page.goto('/broken');
}
