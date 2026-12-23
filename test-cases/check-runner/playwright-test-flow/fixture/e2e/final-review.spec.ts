import { expect, type Page } from "@playwright/test";

import { test } from "../support/registrars";
import { wrapped } from "../support/unresolved-registrars";
import { buildRegistrar, buildRegistrarRecord, clickOptions, OrderPage } from "../support/final-review";
import * as registrarSupport from "../support/final-review";

const generatedTest = buildRegistrar();
generatedTest("uses a locally bound registrar factory result", async ({ page }) => {
  await page.goto("/orders");
});

async function openOrders({ page }: { page: Page }) {
  await page.goto("/orders");
}

test("registers a named callback", openOrders);

test("uses an unresolved imported trial option", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click(clickOptions);
});

test("returns a stored navigation promise from a page object", async ({ page }) => {
  const orders = new OrderPage(page);
  await orders.open();
});

function useUnknownPageHelper(page: Page) {
  return page.context().newCDPSession(page);
}

test("retains a proved navigation after a later analysis failure", async ({ page }) => { // no-mistakes-disable-line playwright-test-flow -- keep the navigation diagnostic independent of test-level suppression
  await page.goto("/orders");
  await page.goto("/settings");
  await useUnknownPageHelper(page);
});

test("acts on the owner of a positional frame selection", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.frameLocator("iframe").first().last().nth(0).owner().click();
});

type LocalRegistrar = (name: string, callback: (fixtures: { page: Page }) => Promise<void>) => void;
const localRegistrar: LocalRegistrar = () => {};
localRegistrar("registers a fixture-shaped callback with an unrelated function", async ({ page }) => {
  await page.goto("/orders");
});

const { register: destructuredRegistrar } = buildRegistrarRecord();
destructuredRegistrar("uses a destructured factory result outside the supported shape", async ({ page }) => {
  await page.goto("/orders");
});

const namespaceRegistrar = registrarSupport.buildRegistrar();
namespaceRegistrar("uses a namespace factory outside the supported shape", async ({ page }) => {
  await page.goto("/orders");
});

wrapped("reports a named callback on an unresolved registrar", openOrders);
const arrowCallback = async ({ page }: { page: Page }) => {
  await page.goto("/orders");
};
generatedTest("reports an arrow callback on an unresolved registrar", arrowCallback);

const functionCallback = async function ({ page }: { page: Page }) {
  await page.goto("/orders");
};
generatedTest("reports a function expression on an unresolved registrar", functionCallback);

const callbacks = { openOrders };
test("reports an opaque property callback", callbacks.openOrders);
test("reports an opaque computed property callback", callbacks["openOrders"]);

let stableRegistrar = buildRegistrar();
stableRegistrar("reports an unreassigned let registrar", async ({ page }) => {
  await page.goto("/orders");
});

test("tracks a new page from the current page context", async ({ page }) => {
  const other = await page.context().newPage();
  await other.goto("/orders");
  await other.getByRole("button").click();
});

test("checks composed locators on the same page", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button").click();
  await expect(
    page.getByRole("heading").and(page.getByText("Orders")).or(page.getByText("Sales")),
  ).toBeVisible();
});

test("reports a locator composition across pages", async ({ page, context }) => {
  const other = await context.newPage();
  await page.goto("/orders");
  await expect(page.getByRole("heading").or(other.getByText("Orders"))).toBeVisible();
});

test("reports an unawaited browser-context page creation", async ({ context }) => {
  const other = context.newPage();
  await (await other).goto("/orders");
});

function buildCallback() {
  return openOrders;
}

test("reports a callback returned by a factory", buildCallback());
