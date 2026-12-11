import { expect } from "@playwright/test";
import AssignedOrders, { ComputedFieldOrders, ConfiguredOrders, DefaultedLocatorOrders, InheritedOrders } from "../support/assigned";
import { expect as fixtureExpect, test } from "../support/index";
import { test as ambiguous } from "../support/ambiguous";
import { test as unrelated } from "../support/other-runner";

test.only("checks the destination through a direct constructor assignment", async function ({ page }) {
  const orders = new AssignedOrders(page, "/orders");
  await orders.open();
  const heading = await orders.heading();
  await expect(heading).not.toBeHidden();
  await orders.filter();
});

test("a conditional callback stays outside static analysis", async ({ page }) => {
  await page.goto("/");
  if (page.url()) await page.getByRole("button").click();
});

test("skips a computed navigation", async ({ page }) => {
  const action = "goto";
  await page[action]("/");
});

test("skips a mutable receiver", async ({ page }) => {
  let activePage = page;
  await activePage.goto("/");
  activePage = page;
});

test("does not guess a page for an unsupported constructor", async ({ page }) => {
  const orders = new InheritedOrders(page, "/orders");
  await orders.open();
});

test("does not assume a dynamic method performs a user action", async ({ page }) => {
  const orders = new AssignedOrders(page, "/orders");
  await orders.open();
  await orders.unsupported(async () => {
    await page.getByRole("button").click();
  });
});

test("recognizes a smoke title @smoke", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
  await page.getByRole("button").click({ trial: true });
});

const details = { timeout: 30_000 };
test("recognizes a smoke tag array", { ...details, tag: ["@slow", "@smoke"] }, async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

unrelated("skips another runner's registrar", async ({ page }) => {
  await page.goto("/");
});

test("requires an assertion before the next navigation @smoke", async ({ page }) => {
  const orders = new AssignedOrders(page, "/orders");
  await orders.open();
  await orders.open();
  await expect(orders.page).toHaveURL("/orders");
});

test("checks navigation when the callback saves the response", async ({ page }) => {
  const response = await page.goto("/status");
  expect(response).not.toBeNull();
});

test("keeps checking after a soft assertion from a fixture re-export @smoke", async ({ page }) => {
  await page.goto("/start");
  await fixtureExpect.soft(page).toHaveURL("/start");
  await page.goto("/finish");
  return;
});

ambiguous("does not guess which fixture registrar wins", async ({ page }) => {
  await page.goto("/orders");
});

test("skips a constructor with runtime setup", async ({ page }) => {
  const orders = new ConfiguredOrders(page);
  await orders.open();
});

test("skips a constructor with a computed field assignment", async ({ page }) => {
  const orders = new ComputedFieldOrders(page);
  await orders.open();
});

test("skips callbacks whose page object uses defaulted constructor parameters", async ({ page }) => {
  const orders = new DefaultedLocatorOrders(page);
  await orders.open();
  await expect(orders.heading).toBeVisible();
  await page.getByRole("button", { name: "Filter" }).click();
});
