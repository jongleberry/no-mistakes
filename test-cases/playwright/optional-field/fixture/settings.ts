import type { Page } from '@playwright/test';

export class Settings {
  open(page: Page) {
    return page.goto('/settings');
  }
}
