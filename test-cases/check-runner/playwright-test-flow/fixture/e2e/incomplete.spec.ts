import { test as missingModule } from "../support/not-present";
import { missingExport } from "../support/registrars";
import { test as ambiguous } from "../support/ambiguous";
import { test } from "../support/registrars";
import { makeRegistrar, selected, wrapped } from "../support/unresolved-registrars";
import { ContextOrders, OptionsOrders, Orders } from "../support/orders";
import { test as otherRunner } from "../support/other-runner";
import { expect } from "@playwright/test";
missingModule("cannot resolve the registrar module", async ({ page }) => {
  await page.goto("/orders");
});

missingExport("cannot find the registrar export", async ({ page }) => {
  await page.goto("/orders");
});

ambiguous("cannot select between conflicting star exports", async ({ page }) => {
  await page.goto("/orders");
});

selected("cannot resolve a conditional fixture initializer", async ({ page }) => {
  await page.goto("/orders");
});

wrapped("cannot evaluate a custom registrar wrapper", async ({ page }) => {
  await page.goto("/orders");
});

test("cannot follow a page passed to an unknown helper", async ({ page }) => {
  await page.goto("/orders");
  await performInteraction(page);
});

test("cannot evaluate a page object call with arguments", async ({ page }) => {
  const orders = new Orders(page);
  await orders.refresh({ force: true });
});

test("reports a resolvable test after an incomplete test", async ({ page }) => {
  await page.goto("/orders");
});

otherRunner("ignores a registrar provided by Vitest", async ({ page }) => {
  await page.goto("/orders");
});

test("cannot follow a context passed to a page object", async ({ context }) => {
  const orders = new ContextOrders(context);
  await orders.open();
});

test("cannot follow a page object given a fixture in an options object", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForURL("/orders");
  const options = { ...{ page } };
  const orders = new OptionsOrders(options);
  await orders.refresh();
});

test("cannot follow a nested fixture value passed in an array", async ({ page }) => {
  const sources = [...[page]];
  await performInteraction(sources);
});

test("cannot resolve a fixture container member as a page", async ({ page }) => {
  const details = { page };
  await details.page.goto("/orders");
});

test("cannot resolve a call on a fixture container", async ({ page }) => {
  const details = { page, getPage() { return page; } };
  const target = details.getPage();
  await target.goto("/orders");
});

test("does not ignore a navigation inside an optional array element", async ({ page }) => {
  await page.goto("/orders");
  const responses = [await page.waitForURL("/orders"), (await page.goto("/settings"))?.status()];
  await page.getByRole("button", { name: "Save" }).click();
});

test("does not assume ordering in an awaited batch of Playwright calls", async ({ page }) => {
  await Promise.all([
    await page.goto("/orders"),
    page.waitForURL("/orders"),
    page.getByRole("button", { name: "Filter" }).click(),
  ]);
});

test("does not ignore a navigation inside an object property", async ({ page }) => {
  const result = { status: (await page.goto("/orders"))?.status() };
  await page.getByRole("button", { name: "Filter" }).click();
});

test("awaits an assertion alias inside an array", async ({ page }) => {
  await page.goto("/orders");
  const destination = expect(page);
  const checks = [await destination.toHaveURL("/orders")];
  await page.getByRole("button").click();
});


test("keeps a registration with an unsupported callback", async ({ page }) => {
  if (shouldNavigate()) {
    await page.goto("/orders");
  }
});

test("detects navigation inside a template substitution", async ({ page }) => {
  const result = `status ${await page.goto("/orders")}`;
  console.log(result);
});

test("cannot infer whether the only action is a trial", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ trial: isDryRun() });
});

test("cannot infer what an opaque spread overrides", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ trial: false, ...actionOptions });
});

makeRegistrar()("keeps the fixture-bearing factory registration", async ({ page }) => {
  await page.goto("/orders");
});
