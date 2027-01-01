export class Desk {
  constructor(readonly page) {}

  async open() {
    await this.page.goto("/reserved");
    await this.page.goto("/last");
    if (flag) return this.page;
    return this.page.getByRole("link");
  }
}
