import type { Page } from "@playwright/test";

export async function visit(page: Page) {
  await page.goto("/roost");
}

export async function replaced(page: Page) {
  await page.goto("/roost");
}

replaced = async () => {};

export class ChangedAviary {
  constructor(readonly page: Page) {}
  async arrive() {
    await this.page.goto("/roost");
  }
}

ChangedAviary.prototype.arrive = async () => {};

export class Aviary {
  constructor(readonly page: Page, label = "orders") {}

  async arrive() {
    await this.page.goto("/roost");
  }
}
