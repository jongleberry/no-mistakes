import type { Page } from '@playwright/test';

export async function visitMarket(page: Page) {
  await page.goto('/market#pears');
}
