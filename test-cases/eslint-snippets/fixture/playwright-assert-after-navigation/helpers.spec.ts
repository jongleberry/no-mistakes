import { expect, test, type Page } from "@playwright/test";

async function goToSettings(target: Page) {
  await target.goto("/settings");
}

const checkSettings = (target: Page) => expect(target.getByRole("heading")).toHaveText("Settings");

test("misses the settings assertion", async ({ page }) => {
  await goToSettings(page);
});

test("asserts in helpers", async ({ page }) => {
  await goToSettings(page);
  await checkSettings(page);
});

test("passes a page through a defaulted helper parameter", async ({ page }) => {
  async function openOrders(destination = page) {
    await destination.goto("/orders");
  }
  await openOrders(page);
});

test("uses a default that refers to the page fixture", async ({ page }) => {
  async function openOrders(destination = page) {
    await destination.goto("/orders");
  }
  await openOrders();
});

test("uses a default that refers to an earlier argument", async ({ page }) => {
  async function openOrders(origin: Page, destination = origin) {
    await destination.goto("/orders");
  }
  await openOrders(page);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("applies parameter defaults for void 0", async ({ page }) => {
  async function openOrders(destination = page) {
    await destination.goto("/orders");
  }
  await openOrders(void 0);
});

test("applies parameter defaults for an explicit undefined binding", async ({ page }) => {
  async function openOrders(origin: Page, destination = origin) {
    await destination.goto("/orders");
  }
  const missing = undefined;
  await openOrders(page, missing);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("does not apply parameter defaults for an unresolved argument", async ({ page }) => {
  async function openOrders(destination = page) {
    await destination.goto("/orders");
  }
  const maybePage = (globalThis as { page?: Page }).page as Page;
  await openOrders(maybePage);
});

test("stops at recursive helpers and generators and inspects computed and spread operands", async ({
  page,
}) => {
  async function walk(depth: number) {
    if (depth > 0) await walk(depth - 1);
  }
  function* stream() {
    yield 1;
  }
  async function abort(): Promise<string> {
    throw new Error("stop");
  }
  async function take(..._args: string[]) {}
  const runners = { run: async (_x: number) => {} };
  await page.goto("/orders");
  await walk(2);
  stream();
  await runners["run"](...[1]);
  await take(...["a"]);
  if (process.env.THROW_IN_ARG) {
    await take(await abort());
  }
  if (process.env.THROW_IN_INIT) {
    const first = await abort(),
      second = 1;
    void second;
  }
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("ignores reassigned variables, rest fixtures, optional newPage, and non-browser receivers", async ({
  page,
  context,
  ..._rest
}) => {
  let mutable = page;
  mutable = page;
  await mutable.goto("/reassigned");
  const optionalPopup = await context?.newPage();
  if (optionalPopup) {
    await optionalPopup.goto("/optional-popup");
  }
  const custom = {
    newContext: async () => ({ newPage: async () => ({ goto: async (_url: string) => {} }) }),
    locator: () => ({ click: async () => {} }),
  };
  const customCtx = await custom.newContext();
  const customPage = await customCtx.newPage();
  await customPage.goto("/custom");
  await custom.locator().click();
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

async function openFromOptions({ page }: { page: any }) {
  await page.goto("/orders");
}

test("tracks a page passed through an object argument", async ({ page }) => {
  await openFromOptions({ page });
});

test("reports navigation through the default of an omitted argument", async ({ page }) => {
  async function openOrders(origin: Page, destination = origin) {
    await destination.goto("/orders");
  }
  await openOrders(page);
});

test("reports navigation through the default of an explicit undefined argument", async ({ page }) => {
  async function openOrders(origin: Page, destination = origin) {
    await destination.goto("/orders");
  }
  const missing = undefined;
  await openOrders(page, missing);
});

test("does not use a mutable object initializer to resolve a later assertion", async ({ page, context }) => {
  async function verify({ page }: { page: Page }) {
    await expect(page).toHaveTitle("Orders");
  }
  const options = { page };
  await page.goto("/orders");
  options.page = await context.newPage();
  await verify(options);
});
