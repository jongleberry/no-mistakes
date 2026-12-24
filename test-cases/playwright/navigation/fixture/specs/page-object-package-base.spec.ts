import { test } from '@playwright/test';
import { CompanyPage } from 'company-pages';

class LobbyPage extends CompanyPage {
  constructor(page: unknown) {
    super(page);
  }

  async ready() {
    await this.page.goto('/lobby');
  }
}

test('waits for the lobby', async ({ page }) => {
  await new LobbyPage(page).start();
});
