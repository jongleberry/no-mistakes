import type { Page } from '@playwright/test';

export class CatalogPage {
  constructor(readonly page: Page) {}

  async open() {
    await this.page.goto('/catalog');
  }
}
