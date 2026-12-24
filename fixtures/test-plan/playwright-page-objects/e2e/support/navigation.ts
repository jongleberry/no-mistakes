import type { Page } from '@playwright/test';

export async function openReports(page: Page) {
  await page.goto('/reports');
}

export async function openPath(page: Page, path: string) {
  await page.goto(path);
}
