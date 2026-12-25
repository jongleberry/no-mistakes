import type { Page } from '@playwright/test';

export class TabPage {
  private path?: string;

  constructor(private readonly page: Page) {}

  async open(tab = '') {
    await this.page.goto(`/settings/${tab || 'general'}`);
  }

  async openSection(section = '') {
    await this.page.goto(`/help${section && `/${section}`}`);
  }

  async openTopic(topic = '') {
    await this.page.goto(`/docs${topic ?? '/all'}`);
  }

  async openOption(options?: { path?: string }) {
    await this.page.goto(options?.path ?? '/options');
  }

  async openCurrent() {
    await this.page.goto(this.path ?? '/first');
  }

  async openRemembered() {
    await this.page.goto((this.path ||= '/remembered'));
  }

  use(path: string) {
    this.path = path;
  }
}
