import { BasePage } from './base-page';

export class OrderPage extends BasePage {
  get path() {
    return '/orders';
  }

  override async open() {
    await this.page.goto('/orders/all');
  }

  async openWithBase() {
    await super.open();
  }
}
