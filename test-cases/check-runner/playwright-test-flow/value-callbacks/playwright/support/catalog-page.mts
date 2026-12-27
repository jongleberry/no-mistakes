import type { Page } from '@playwright/test';

declare const labels: string[];
declare const sessionPage: Page;

export class CatalogPage {
  constructor(readonly page: Page) {}

  async open() {
    await this.page.goto('/catalog');
  }

  async getFormattedLabels() {
    const formatted = labels.map((l) => l.trim());
    return formatted;
  }

  async getSerializedLabels() {
    const serialized = labels.map((l) => JSON.stringify(l));
    return serialized;
  }

  async runPending() {
    const clickAction = (p: Page) => p.getByRole('button').click();
    const pending = clickAction(sessionPage);
    return pending;
  }
}
