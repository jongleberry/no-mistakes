import type { Page } from '@playwright/test';

export abstract class BasePage {
  protected readonly page: Page;

  constructor(page: Page) {
    this.page = page;
  }

  abstract get path(): string;

  async visit() {
    await this.page.goto(this.path);
  }

  async open() {
    await this.page.goto('/base');
  }
}
