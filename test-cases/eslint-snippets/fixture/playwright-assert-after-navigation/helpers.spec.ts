import { expect, test, type Page } from "@playwright/test";
import { goToOrders, checkOrders } from "./orders";
import { goSomewhere } from "./orders-implementation";

async function goToSettings(target: Page) {
  await target.goto("/settings");
}

const checkSettings = (target: Page) => expect(target.getByRole("heading")).toHaveText("Settings");

test("misses the settings assertion", async ({ page }) => {
  await goToSettings(page);
});

test("misses the orders assertion", async ({ page }) => {
  await goToOrders(page);
});

test("asserts in helpers", async ({ page }) => {
  await goToSettings(page);
  await checkSettings(page);
  await goToOrders(page);
  await checkOrders(page);
});

test("uses a dynamically selected helper", async ({ page }) => {
  await goSomewhere(page);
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
