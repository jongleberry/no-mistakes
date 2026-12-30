import { test, type Page } from '@playwright/test';
import type { Server } from './server';
import type { Settings } from './settings';

class Client {
  server?: Server;
  settings?: Settings;

  open(page: Page) {
    this.server?.launch(page);
    return this.settings?.open(page);
  }
}

test('opens settings', async ({ page, settings }) => {
  const client = new Client();
  client.settings = settings;
  await client.open(page);
});
