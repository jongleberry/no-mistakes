import type { Page } from "@playwright/test";

export default class {
  constructor(private readonly page: Page) {}

  async open() {
    await this.page.goto("/orders");
  }
}
