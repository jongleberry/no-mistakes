import { test } from '@playwright/test';
import * as navigation from '../helpers/navigation';

test('opens invoices', async ({ page }) => {
  await navigation.openInvoices(page);
});
