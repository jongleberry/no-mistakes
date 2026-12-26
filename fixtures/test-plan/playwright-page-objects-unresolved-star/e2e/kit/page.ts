export class P {
  constructor(readonly page: any) {}
  async open(to: any) {
    await this.page.goto(to);
  }
}
