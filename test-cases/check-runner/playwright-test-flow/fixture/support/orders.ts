import type { BrowserContext, Locator, Page } from "@playwright/test";

export class Orders {
  readonly heading: Locator;

  constructor(private readonly page: Page) {
    this.heading = page.getByRole("heading", { name: "Orders" });
  }

  async open() {
    await this.page.goto("/orders");
  }

  async refresh() {
    await this.page.getByRole("button", { name: "Refresh" }).click();
  }
}

export class ContextOrders {
  constructor(private readonly context: BrowserContext) {}

  async open() {
    const page = await this.context.newPage();
    await page.goto("/orders");
  }
}

export class OptionsOrders {
  constructor(private readonly options: { page: Page }) {}

  async refresh() {
    await this.options.page.getByRole("button", { name: "Refresh" }).click();
  }
}
