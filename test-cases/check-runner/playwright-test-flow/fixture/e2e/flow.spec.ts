import { expect, test } from "@playwright/test";
import { test as scenario } from "../support/registrars";
import { Orders } from "../support/orders";

scenario("missing assertion and action", async ({ page }) => {
  await page.goto("/orders");
});

test("missing checks after the helper navigates", async ({ page }) => {
  const orders = new Orders(page);
  await orders.open();
});

test("asserts against the page object and interacts inside a helper", async ({ page }) => {
  const orders = new Orders(page);
  await orders.open();
  await expect(orders.heading).toBeVisible();
  await orders.refresh();
});

scenario("a second page assertion does not confirm the first page", async ({ page, context }) => {
  const secondPage = await context.newPage();
  const orders = new Orders(secondPage);
  await page.goto("/orders");
  await expect(orders.heading).toBeVisible();
  await secondPage.mouse.click(10, 10);
});

scenario("a boolean assertion does not confirm a destination", async ({ page }) => {
  const orders = new Orders(page);
  await page.goto("/orders");
  expect(await orders.heading.isVisible()).toBe(true);
  await orders.refresh();
});

scenario("a smoke test opts out of interaction", { tag: "@smoke" }, async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
});

test("direct cases are handled by the lint", async ({ page }) => {
  await page.goto("/orders");
});

scenario("suppressed", async ({ page }) => { // no-mistakes-disable-line playwright-test-flow -- allows a navigation-only example
  // no-mistakes-disable-next-line playwright-test-flow -- leaves the destination unchecked
  await page.goto("/orders");
});
