import { test } from '@playwright/test';
import type { Page } from '@playwright/test';

const Billing = class {
  page!: Page;

  async open() {
    await this.page.goto('/billing');
  }
};

test('opens billing', async ({ page }) => {
  const billing = new Billing();
  billing.page = page;
  await billing.open();
});
