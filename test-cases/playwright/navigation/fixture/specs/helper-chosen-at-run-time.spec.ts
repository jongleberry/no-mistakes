import { test } from '@playwright/test';
import { openInvoices, openReports } from '../helpers/navigation';

const open = process.env.INVOICES ? openInvoices : openReports;

test('opens one of two', async ({ page }) => {
  await open(page);
});
