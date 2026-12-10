import type { Page } from "@playwright/test";

export default class AssignedOrders {
  static path() {
    return "/orders";
  }

  readonly "label" = "Orders";
  readonly page: Page;

  constructor(page: Page) {
    this.page = page;
  }

  async open() {
    await this.page.goto("/orders");
  }

  async filter() {
    return await this.page.getByRole("button", { name: "Filter" }).click();
  }

  async unsupported(action: () => Promise<void>) {
    await action();
  }
}

export class InheritedOrders extends AssignedOrders {}
