import type { Page } from "@playwright/test";

export class Panels {
  constructor(private readonly page: Page) {}

  readonly first = this.page.locator("iframe").filter({ visible: true }).first().contentFrame();
  readonly second = this.page.locator("iframe").filter({ visible: true }).last().contentFrame();
}
