import type { Page } from "@playwright/test";

export class CartPage {
  constructor(private page: Page) {}

  async open() {
    await this.page.goto("http://localhost:3000/cart");
  }
}
