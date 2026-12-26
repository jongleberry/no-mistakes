import type { Page } from '@playwright/test';

declare const sessionPage: Page;

export class CatalogPage {
  constructor(readonly page: Page) {}

  async open() {
    await this.page.goto('/catalog');
  }

  async runPending() {
    const clickAction = (p: Page) => p.getByRole('button').click();
    const pending = clickAction(sessionPage);
    return pending;
  }
}
