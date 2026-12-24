import { expect, test } from '@playwright/test';
import { InvoicesPage } from './support/invoices-page';

test('opens invoices', async ({ page }) => {
  await new InvoicesPage(page).open();
  await expect(page.getByRole('heading')).toHaveText('Invoices');
});
