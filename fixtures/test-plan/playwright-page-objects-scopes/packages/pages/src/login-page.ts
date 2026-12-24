import type { Page } from '@playwright/test';

export class LoginPage {
  constructor(private readonly page: Page) {}

  async open() {
    await this.page.goto('/login');
  }

  async openPrivate() {
    await this.page.goto('/private');
  }

  async openStart() {
    await this.page.goto(process.env.START_URL!);
  }
}
