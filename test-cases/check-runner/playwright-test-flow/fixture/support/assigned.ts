import type { Locator, Page } from "@playwright/test";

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
    const options = { delay: 0, trial: true };
    return await this.page.keyboard.press("Enter", options);
  }

  async unsupported(action: () => Promise<void>) {
    await action();
  }
}

export class InheritedOrders extends AssignedOrders {}

export class ConfiguredOrders {
  constructor(readonly page: Page) {
    page.setDefaultTimeout(30_000);
  }

  async open() {
    await this.page.goto("/orders");
  }
}

export class ComputedFieldOrders {
  readonly page: Page;

  constructor(page: Page) {
    this["page"] = page;
  }

  async open() {
    await this.page.goto("/orders");
  }
}

export class DefaultedLocatorOrders {
  constructor(readonly page: Page, readonly heading: Locator = page.getByRole("heading")) {}

  async open() {
    await this.page.goto("/orders");
  }
}
