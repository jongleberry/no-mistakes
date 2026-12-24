import type { Page } from '@playwright/test';

export class SettingsPage {
  constructor(
    private readonly page: Page,
    private readonly path = '/settings',
  ) {}

  async open() {
    await this.page.goto(this.path);
  }
}

export class HomePage {
  constructor(private readonly page: Page) {}

  async open() {
    await this.page.goto('/home');
  }
}
