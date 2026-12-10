import { expect, type Page } from "@playwright/test";

import { test } from "../support/registrars";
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
  return page.title();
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
