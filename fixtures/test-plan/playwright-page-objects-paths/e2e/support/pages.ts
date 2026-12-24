import type { Page } from '@playwright/test';

class BasePage {
  readonly page: Page;
  readonly path: string;

  constructor(page: Page, path: string) {
    this.page = page;
    this.path = path;
  }

  async open() {
    await this.page.goto(this.path);
  }
}

export class SettingsPage extends BasePage {
  constructor(page: Page) {
    super(page, '/settings');
  }

  async openTab(tab: string) {
    await this.page.goto(`/settings/${tab}`);
  }
}

export class BillingPage extends BasePage {
  constructor(page: Page) {
    super(page, '/billing');
  }
}

export class DocumentPage extends BasePage {}
