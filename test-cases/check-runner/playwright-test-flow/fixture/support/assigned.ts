import type { Page } from "@playwright/test";

export default class AssignedOrders {
  static path() {
    return "/orders";
  }

  readonly "label" = "Orders";
  readonly page: Page;

  constructor(page: Page, readonly path: string) {
    this.page = page;
  }

  async open() {
    return this.page.goto(this.path);
  }

  async heading() {
    return this.page.getByRole("heading");
  }

  async filter() {
    return await this.page.keyboard.press("Enter");
  }

  async unsupported(action: () => Promise<void>) {
    await action();
  }
}

export class InheritedOrders extends AssignedOrders {}
