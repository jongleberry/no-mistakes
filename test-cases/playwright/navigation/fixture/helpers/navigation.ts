import type { Page } from '@playwright/test';

export async function openReports(page: Page) {
  await page.goto('/reports');
}

export async function openInvoices(page: Page) {
  await page.goto('/invoices');
}

export async function openPath(page: Page, path = '/home') {
  await page.goto(path);
}

export function withLogin(run: (page: Page) => Promise<void>) {
  return async ({ page }: { page: Page }) => {
    await page.goto('/login');
    await run(page);
  };
}

export default async function openDashboard(page: Page) {
  await page.goto('/dashboard');
}
