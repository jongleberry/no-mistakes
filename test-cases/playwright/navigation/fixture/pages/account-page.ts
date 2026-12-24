import type { Page } from '@playwright/test';

export class AccountPage {
  #page: Page;
  private url = '/account';

  constructor(page: Page) {
    this.#page = page;
  }

  open = async () => {
    await this.goto(this.url);
  };

  static async openFor(page: Page) {
    const account = new AccountPage(page);
    await account.open();
    return account;
  }

  private async goto(path: string) {
    await this.#page.goto(path);
  }
}
