import { go } from '../helpers/go';

export class Shelf {
  constructor(page, url) {
    this.page = page;
    this.url = url;
  }

  async open() {
    const url = this.url;
    await go(this.page, { url });
  }
}
