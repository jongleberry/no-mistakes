import type { Page } from '@playwright/test';

export class Server {
  launch(page: Page) {
    return page.goto('/server');
  }
}
