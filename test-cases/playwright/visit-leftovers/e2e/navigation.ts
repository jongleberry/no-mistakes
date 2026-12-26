export async function visit(page) {
  await page.goto("/stored");
}

export class Masked {
  arrive;
  constructor(private page) {}
  async arrive() {
    await this.page.goto("/stored");
  }
}

export async function partial(page, url) {
  await page.goto("/stored");
  await page["goto"](url);
}

async function local(page) {
  await page.goto("/stored");
}

class View {
  page: Page;
  constructor(page) {
    this.page = page;
  }
  async arrive() {
    await this.page.goto("/stored");
  }
}

export { local, local as openRoost, View, View as Room };

export class Declared {
  declare arrive: () => Promise<void>;
  constructor(private page) {}
  async arrive() {
    await this.page.goto("/stored");
    await this.page["goto"](url);
  }
}

async function changed(page) {
  await page.goto("/stored");
}
changed = replacement;
export { changed as unstable };
