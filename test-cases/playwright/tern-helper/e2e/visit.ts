import type { Page } from "@playwright/test";

export async function visit(page: Page) {
  await page.goto("/roost");
}

export class Aviary {
  constructor(readonly page: Page) {}

  async arrive() {
    await this.page.goto("/roost");
  }
}
