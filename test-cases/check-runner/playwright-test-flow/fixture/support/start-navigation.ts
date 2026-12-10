import type { Page } from "@playwright/test";

export class StartNavigation {
  readonly ready;

  constructor(readonly page: Page) {
    this.ready = page.goto("/orders");
  }
}
