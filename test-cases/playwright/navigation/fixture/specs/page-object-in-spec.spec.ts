import { test } from '@playwright/test';
import type { Page } from '@playwright/test';

class CartPage {
  readonly page: Page;

  constructor(page: Page) {
    this.page = page;
  }

  async open() {
    await this.page.goto('/cart');
  }
}

test('opens the cart', async ({ page }) => {
  await new CartPage(page).open();
});
