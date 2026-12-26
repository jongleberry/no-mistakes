import type { Page, Locator } from "@playwright/test";

export class Aviary {
  constructor(readonly page: Page) {}
  async arrive() {
    await this.page.goto("/stored");
  }
}

export class Field {
  readonly title = "birds";
  constructor(readonly page: Page) {}
  async arrive() {
    await this.page.goto("/field");
  }
}

export class Guide {
  readonly page: Page;
  readonly heading: Locator;
  constructor(page: Page) {
    this.page = page;
    this.heading = page.getByRole("heading");
  }
  async arrive() {
    await this.page.goto("/assigned");
  }
}

export async function two(page: Page) {
  const label = "hello";
  console.log("opening");
  await page.goto("/second");
}

export async function direct(page: Page) {
  await page.goto("/barrel");
}
export async function original(page: Page) {
  await page.goto("/renamed");
  await page.waitForLoadState();
}
export async function inside(page: Page) {
  await page.goto("/nested");
}

export async function conditional(page: Page) {
  if (process.env.OPEN) await page.goto("/uncertain");
}

export async function computed(page: Page) {
  await page.goto(process.env.PATHNAME || "/uncertain");
}

export class Wrong {
  readonly page: Page;
  constructor(page: Page, other: Page) {
    this.page = other;
  }
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

export class Masked {
  constructor(readonly page: Page) {
    this.arrive = async () => {};
  }
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

export async function changed(page: Page) {
  page = await page.context().newPage();
  await page.goto("/uncertain");
}

export class Overwritten {
  constructor(readonly page: Page) {
    this.page = page;
  }
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

export class Conditional {
  page?: Page;
  constructor(page: Page) {
    if (process.env.OPEN) this.page = page;
  }
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

export class Getter {
  constructor(readonly source: Page) {}
  get page() {
    return this.source.context().pages()[1];
  }
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

class Base {
  constructor(readonly page: Page) {}
}

export class Derived extends Base {
  async arrive() {
    await this.page.goto("/uncertain");
  }
}

export async function tour(page: Page) {
  await page.goto("/stored", { timeout: 1000 });
  await page.goto("/field");
}

export async function partial(page: Page) {
  await page.goto("/stored");
  if (process.env.OPEN) await page.goto("/uncertain");
}

export async function closed(page: Page) {
  await page.close();
  await page.goto("/uncertain");
}

export class Orders {
  constructor(readonly page: Page) {}
  async arrive() {
    await this.page.goto("/uncertain");
  }
}
