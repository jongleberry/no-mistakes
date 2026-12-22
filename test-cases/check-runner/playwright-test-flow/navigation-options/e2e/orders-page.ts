import type { Page } from "@playwright/test";

export class OrdersPage {
  readonly page: Page;

  constructor(page: Page) {
    this.page = page;
  }

  async open() {
    await this.page.goto("/orders");
  }

  async openJson() {
    await this.page.goto("/orders.json");
  }
}
