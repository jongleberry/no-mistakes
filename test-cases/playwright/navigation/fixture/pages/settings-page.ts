import type { Page } from '@playwright/test';

export class SettingsPage {
  constructor(readonly page: Page) {}

  async open() {
    await this.page.goto('/settings');
  }

  async openBilling() {
    await this.page.goto('/settings/billing');
  }

  async save() {
    await this.page.getByRole('button', { name: 'Save' }).click();
  }
}
