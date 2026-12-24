import type { Page } from '@playwright/test';
import { SettingsPage } from './settings-page';

export class WelcomePage {
  constructor(
    readonly page: Page,
    private readonly path = '/welcome',
  ) {}

  async open() {
    await this.page.goto(this.path);
  }
}

export class DisposableSettingsPage extends SettingsPage {
  async [Symbol.asyncDispose]() {
    await this.page.close();
  }
}
