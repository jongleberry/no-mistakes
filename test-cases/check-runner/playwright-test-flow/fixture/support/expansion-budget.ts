import type { Page } from "@playwright/test";

export class OrdersPage {
  constructor(private readonly page: Page) {}

  async expand0() {
    await this.page.getByRole("heading").textContent();
  }

  async expand1() {
    await this.expand0();
    await this.expand0();
  }

  async expand2() {
    await this.expand1();
    await this.expand1();
  }

  async expand3() {
    await this.expand2();
    await this.expand2();
  }

  async expand4() {
    await this.expand3();
    await this.expand3();
  }

  async expand5() {
    await this.expand4();
    await this.expand4();
  }

  async expand6() {
    await this.expand5();
    await this.expand5();
  }

  async expand7() {
    await this.expand6();
    await this.expand6();
  }

  async expand8() {
    await this.expand7();
    await this.expand7();
  }

  async deep0() {
    await this.expand8();
  }

  async deep1() {
    await this.deep0();
  }

  async deep2() {
    await this.deep1();
  }

  async deep3() {
    await this.deep2();
  }

  async deep4() {
    await this.deep3();
  }

  async deep5() {
    await this.deep4();
  }

  async deep6() {
    await this.deep5();
  }

  async deep7() {
    await this.deep6();
  }
}
