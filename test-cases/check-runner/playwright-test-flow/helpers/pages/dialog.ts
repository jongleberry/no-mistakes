export class Dialog {
  constructor(page) {
    this.page = page;
  }

  async isVisible() {
    await this.page.goto('/dialog');
  }
}
