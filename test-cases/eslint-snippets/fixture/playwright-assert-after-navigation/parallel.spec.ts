import { expect, test, type Page } from "@playwright/test";
import { checkOrders, goToOrders } from "./orders";

test("navigates in a promise group", async ({ page }) => {
  await Promise.all([page.goto("/orders")]);
});

test("checks concurrently with navigation", async ({ page }) => {
  await Promise.all([
    page.goto("/orders"),
    expect(page.getByRole("heading")).toHaveText("Orders"),
  ]);
});

test("uses concurrent helpers that navigate and assert", async ({ page }) => {
  await Promise.all([goToOrders(page), checkOrders(page)]);
});

test("waits for a click-driven navigation", async ({ page }) => {
  await Promise.all([page.waitForURL("/orders"), page.getByRole("link").click()]);
});

test("asserts after the group finishes", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), page.waitForURL("/orders")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("checks an already settled navigation inside the group", async ({ page }) => {
  await page.goto("/orders");
  await Promise.all([expect(page.getByRole("heading")).toHaveText("Orders"), page.title()]);
});

test("checks two independently opened tabs", async ({ page, context }) => {
  const other = await context.newPage();
  await Promise.all([page.goto("/orders"), other.goto("/settings")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await expect(other.getByRole("heading")).toHaveText("Settings");
});

async function waitForOrders(page: Page) {
  await page.waitForURL("/orders");
}

test("waits for the click through a helper", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), waitForOrders(page)]);
});

test("waits for the click through a nested group", async ({ page }) => {
  await Promise.all([
    page.getByRole("link").click(),
    Promise.all([page.waitForURL("/orders")]),
  ]);
});

test("waits through a helper that also checks the destination", async ({ page }) => {
  async function waitAndCheck() {
    await page.waitForURL("/orders");
    await expect(page.getByRole("heading")).toHaveText("Orders");
  }
  await Promise.all([page.getByRole("link").click(), waitAndCheck()]);
});

test("waits for a URL with neither an action nor a navigation", async ({ page }) => {
  await Promise.all([waitForOrders(page), page.title()]);
});

test("reaches a second page from the URL confirmation helper", async ({ page }) => {
  async function continueToSettings() {
    await page.waitForURL("/orders");
    await page.goto("/settings");
  }
  await Promise.all([page.getByRole("link").click(), continueToSettings()]);
  await expect(page.getByRole("heading")).toHaveText("Settings");
});

test("aborts while collecting destination details", async ({ page }) => {
  async function abortCollection() {
    throw new Error("Collection failed");
  }
  await page.goto("/orders");
  await Promise.all([page.title(), abortCollection()]);
});
