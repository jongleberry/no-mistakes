import type { Page } from '@playwright/test';
import { OrderPage } from './order-page';
import { SettingsPage } from './settings-page';

export class App {
  readonly settings: SettingsPage;
  readonly orders: OrderPage;

  constructor(page: Page) {
    this.settings = new SettingsPage(page);
    this.orders = new OrderPage(page);
  }
}
