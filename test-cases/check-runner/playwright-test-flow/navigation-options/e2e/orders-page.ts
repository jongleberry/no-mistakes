import type { Page } from "@playwright/test";

declare const flag: boolean;

export class OrdersPage {
  readonly page: Page;
  readonly p = this.page;

  constructor(page: Page) {
    this.page = page;
  }

  async open() {
    await this.page.goto("/orders");
  }

  async openJson() {
    await this.page.goto("/orders.json");
  }

  async openConditional() {
    if (flag) {
      await this.page.goto("/orders");
      return;
    }
  }

  async openPreview() {
    return await this.page.waitForEvent("popup");
  }

  async getPage() {
    return this.page;
  }

  async openMaybePopup() {
    if (flag) {
      return await this.page.waitForEvent("popup");
    }
    return this.page;
  }
}
