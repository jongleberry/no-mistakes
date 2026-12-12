import type { Locator, Page } from "@playwright/test";

export class QuotedPanel {
  readonly heading: Locator;

  constructor(private readonly page: Page) {
    this.heading = page.getByRole("heading", { name: "Panel" });
  }

  async open() {
    await this.page.goto("/panel");
  }
}

export class TemplatePanel {
  readonly heading: Locator;

  constructor(private readonly page: Page) {
    this.heading = page.getByRole("heading", { name: `Panel` });
  }

  async open() {
    await this.page.goto("/panel");
  }
}

export class DynamicPanel {
  readonly heading: Locator;

  constructor(page: Page) {
    this.heading = page.getByRole("heading", { name: `Panel ${page.url()}` });
  }
}
