import { test as missingModule } from "../support/not-present";
import { missingExport } from "../support/registrars";
import { test as ambiguous } from "../support/ambiguous";
import { test } from "../support/registrars";
import { selected, wrapped } from "../support/unresolved-registrars";
import { ContextOrders, Orders } from "../support/orders";
import { test as otherRunner } from "../support/other-runner";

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
