import { test as base, type Page } from '@playwright/test';
import { BillingPage, DocumentPage, SettingsPage } from './pages';

class App {
  readonly settings: SettingsPage;
  readonly billing: BillingPage;
  readonly terms: DocumentPage;
  readonly privacy: DocumentPage;

  constructor(page: Page) {
    this.settings = new SettingsPage(page);
    this.billing = new BillingPage(page);
    this.terms = new DocumentPage(page, '/terms');
    this.privacy = new DocumentPage(page, '/privacy');
  }
}

export const test = base.extend<{ app: App }>({
  app: async ({ page }, use) => {
    await use(new App(page));
  },
});
