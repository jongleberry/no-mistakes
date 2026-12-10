import { expect } from "@playwright/test";
import { test } from "../support/registrars";

function registerSmokeOrders() {
  test("confirms navigation in a smoke-only function declaration", async ({ page }) => {
    await page.goto("/orders");
    await expect(page).toHaveURL("/orders");
  });
}

const registerSmokeProducts = () => {
  test("confirms navigation in a smoke-only arrow callback", async ({ page }) => {
    await page.goto("/products");
    await expect(page).toHaveURL("/products");
  });
};

const registerSharedOrders = function () {
  test("confirms navigation in a callback reused outside smoke", async ({ page }) => {
    await page.goto("/orders");
    await expect(page).toHaveURL("/orders");
  });
};

test.describe("@smoke declared", registerSmokeOrders);
test.describe("arrow", { tag: "@smoke" }, registerSmokeProducts);
test.describe("@smoke shared", registerSharedOrders);
test.describe("untagged shared", registerSharedOrders);

function registerEscapedOrders() {
  test("confirms navigation in a callback also called outside the suite", async ({ page }) => {
    await page.goto("/orders");
    await expect(page).toHaveURL("/orders");
  });
}

test.describe("@smoke orders with an escaped callback", registerEscapedOrders);
const registerUngrouped = registerEscapedOrders;
registerUngrouped();
