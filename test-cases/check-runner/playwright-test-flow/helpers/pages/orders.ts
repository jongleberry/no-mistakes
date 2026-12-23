import { open } from '../helpers/nav';

export class Orders {
  constructor(readonly page) {}

  async show() {
    await open(this.page, '/orders?mine=1');
  }

  async showAt(url) {
    await this.page.goto(url);
  }
}
