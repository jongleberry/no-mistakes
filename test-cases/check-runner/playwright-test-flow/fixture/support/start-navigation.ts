import type { Page } from "@playwright/test";

export class StartNavigation {
  readonly ready;

  constructor(readonly page: Page) {
    this.ready = page.goto("/orders");
  }
}

export class DynamicHeading {
  readonly heading;

  constructor(readonly page: Page) {
    this.heading = page.getByRole("heading", { name: page.url() });
  }
}
