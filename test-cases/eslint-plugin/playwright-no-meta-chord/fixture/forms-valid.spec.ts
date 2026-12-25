import type * as pw from "@playwright/test";
import type { Page } from "@playwright/test";

export async function namespaced(page: pw.Page) {
  await page.keyboard.press("Meta+Enter");
}

export async function defaulted(page: Page = current()) {
  await page.keyboard.press("Meta+Enter");
}

export async function destructured({ page }: { page: Page }) {
  await page.keyboard.press("Meta+Enter");
}

export async function generic<Page extends FakePage>(page: Page) {
  await page.keyboard.press("Meta+Enter");
}

export class Screen {
  constructor(private page: Page) {
    page.keyboard.press("Meta+Enter");
  }
  async save() {
    await this.page.keyboard.press("Meta+Enter");
  }
}
