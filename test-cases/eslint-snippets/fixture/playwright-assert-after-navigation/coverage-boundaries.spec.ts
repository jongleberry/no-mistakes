import { expect, test, type Page } from "@playwright/test";
import { expect as externalExpect } from "./external";

const identityBlock = <T>(callback: T) => {
  return callback;
};

async function namedCallback({ page }: { page: Page }) {
  await page.goto("/orders");
}

test(
  "reports navigation in a named callback passed through a block identity",
  identityBlock(namedCallback),
);

const choose = <T>(first: T, second: T) => (process.env.ORDERS ? first : second);
const unwrap = <T>({ callback }: { callback: T }) => callback;

test(
  "leaves selection between callbacks outside identity analysis",
  choose(namedCallback, namedCallback),
);
test(
  "leaves destructuring callback wrappers outside identity analysis",
  unwrap({ callback: namedCallback }),
);

const replaceCallback =
  <T>(_callback: T) =>
  async () => {};

test("does not inspect a callback discarded by its wrapper", replaceCallback(namedCallback));

test("reports only the reachable consequent in a literal conditional", async ({ page }) => {
  console.log(true ? await page.goto("/orders") : await page.goto("/unreachable"));
});

test("reports only the reachable alternate in a literal conditional", async ({ page }) => {
  console.log(false ? await page.goto("/unreachable") : await page.goto("/orders"));
});

test("reports a navigation reached through a logical Promise.all member", async ({ page }) => {
  await Promise.all([process.env.ORDERS && page.goto("/orders")]);
});

test("leaves a URL check through an imported expect unknown", async ({ page }) => {
  await page.goto("/orders");
  await externalExpect(page).toHaveURL("/orders");
});

async function openOrders({ page }: { page: Page }) {
  await page.goto("/orders");
}

test("leaves dynamic helper argument keys unresolved", async ({ page }) => {
  const key = process.env.PAGE_KEY as "page";
  await openOrders({ [key]: page });
});

test("leaves a spread inside a helper argument unresolved", async ({ page }) => {
  await openOrders({ ...{ page } });
});

test("does not inspect a local async helper invoked without awaiting", async ({ page }) => {
  openOrders({ page });
});

test("does not inspect later initializers after an awaited helper throws", async ({ page }) => {
  const abort = async () => {
    throw new Error("orders are unavailable");
  };
  const result = await abort(),
    response = await page.goto("/orders");
  console.log(result, response);
});

test("reports a wait grouped inside a helper that confirms a sibling click", async ({ page }) => {
  async function waitInsideGroup() {
    await Promise.all([page.waitForURL("/orders")]);
  }

  await Promise.all([waitInsideGroup(), page.getByRole("link", { name: "Orders" }).click()]);
});

test("a click inside a helper's group still confirms a sibling wait", async ({ page }) => {
  async function clickInsideGroup() {
    await Promise.all([page.getByRole("link", { name: "Orders" }).click()]);
  }

  await Promise.all([page.waitForURL("/orders"), clickInsideGroup()]);
});

test("reports only the wait with a sibling click across independent pages", async ({
  page,
  context,
}) => {
  const other = await context.newPage();
  async function waitForBoth() {
    await page.waitForURL("/orders");
    await other.waitForURL("/settings");
  }

  await Promise.all([waitForBoth(), other.getByRole("link", { name: "Settings" }).click()]);
});

test("reports one sibling confirmation after a helper branches on a different page", async ({
  page,
  context,
}) => {
  const other = await context.newPage();
  async function waitForOrders() {
    if (process.env.SETTINGS) await other.getByRole("link", { name: "Settings" }).click();
    await page.waitForURL("/orders");
  }

  await Promise.all([waitForOrders(), page.getByRole("link", { name: "Orders" }).click()]);
});
