import { expect, test, type Page } from "@playwright/test";

async function checkOrdersThenClickSettings(page: Page) {
  await page.waitForURL("/orders");
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await page.getByRole("link", { name: "Settings" }).click();
}

test("preserves a helper click made after confirming a sibling click", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    checkOrdersThenClickSettings(page),
  ]);
  await page.waitForURL("/settings");
});

test("does not reuse a consumed click for a second awaited URL check", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    await page.waitForURL("/orders"),
  ]);
});

test("does not reuse a consumed click for a promise-valued URL check", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    page.waitForURL("/orders"),
  ]);
});

test("confirms a fresh click with a second awaited URL check", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
  ]);
});

test("confirms a fresh click with a second promise-valued URL check", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    await page.waitForURL("/orders"),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    page.getByRole("link", { name: "Orders" }).click(),
    page.waitForURL("/orders"),
  ]);
});

test("reports an expired navigation when a concurrent helper throws", async ({ page }) => {
  async function navigateThenThrow() {
    await page.goto("/one");
    await page.goto("/two");
    throw new Error("stop");
  }
  await Promise.all([navigateThenThrow()]);
});

test("reports an expired navigation when an awaited helper throws", async ({ page }) => {
  async function navigateThenThrow() {
    await page.goto("/one");
    await page.goto("/two");
    throw new Error("stop");
  }
  await Promise.all([await navigateThenThrow()]);
});

test("reports an expired navigation when an awaited operand throws", async ({ page }) => {
  async function navigateThenThrow() {
    await page.goto("/one");
    await page.goto("/two");
    throw new Error("stop");
  }
  await Promise.all([Promise.resolve(await navigateThenThrow())]);
});
