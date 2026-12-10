import type { Locator, Page } from "@playwright/test";

export class Orders {
  readonly heading: Locator;

  constructor(private readonly page: Page) {
    this.heading = this.page.getByRole("heading");
  }

  async open() {
    await this.page.goto("/orders");
  }

  async refresh() {
    await this.page.getByRole("button", { name: "Refresh" }).click();
  }
}
