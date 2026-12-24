import type { Page } from '@playwright/test';

class TargetPage {
  private path = '/orders';

  constructor(protected readonly page: Page) {}

  get target() {
    return this.path;
  }

  set target(name: string) {
    this.path = `/orders/${name}`;
  }

  async open() {
    await this.page.goto(this.path);
  }

  async openTarget() {
    await this.page.goto(this.target);
  }
}

export class OrderTargetPage extends TargetPage {
  choose(name: string) {
    this.target = name;
  }
}

export class Region {
  private static path = '/regions';

  static set current(name: string) {
    Region.path = `/regions/${name}`;
  }

  static async open(page: Page) {
    await page.goto(Region.path);
  }
}

export const area = {
  path: '/areas',
  set current(name: string) {
    this.path = `/areas/${name}`;
  },
  async open(page: Page) {
    await page.goto(this.path);
  },
};
