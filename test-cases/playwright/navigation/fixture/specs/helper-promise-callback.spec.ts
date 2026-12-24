import { test } from '@playwright/test';

test('opens invoices', async ({ page }) => {
  await import('../helpers/navigation').then((navigation) => navigation.openInvoices(page));
});
