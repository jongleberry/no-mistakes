import type { Page } from '@playwright/test';

export class Settings {
  constructor(readonly page: Page) {}

  open() {
    return this.page.goto('/settings');
  }
}
