import { expect as assert, test } from "@playwright/test";

test("follows a link", async ({ page: tab }) => {
  await tab.getByRole("link", { name: "Orders" }).click();
  await tab.waitForURL("/orders");
});

test("opens a menu via the keyboard", async ({ page }) => {
  await page.locator("nav").press("Enter");
  await assert(page).toHaveURL("/settings");
});

test("checks the destination", async ({ page }) => {
  const link = page.getByRole("link", { name: "Orders" });
  await link.click();
  await page.waitForURL("/orders");
  await assert.soft(page.getByRole("heading")).not.toHaveText("Loading");
});

test("waits without an action", async ({ page }) => {
  await page.waitForURL("/orders");
});

test("waits for the direct navigation without asserting", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForURL("/orders");
});

test("clicks a button without confirming a navigation", async ({ page }) => {
  await page.getByRole("button", { name: "Expand details" }).click();
});

test("misses the assertion after a keyboard action", async ({ page }) => {
  await page.keyboard.press("Enter");
  await page.waitForURL("/settings");
});

test("confirms a conditional click", async ({ page }) => {
  if (process.env.CLICK_LINK) await page.getByRole("link", { name: "Orders" }).click();
  await assert(page).toHaveURL("/orders");
});

test("checks both ways to reach orders", async ({ page }) => {
  if (process.env.CLICK_LINK) {
    await page.getByRole("link", { name: "Orders" }).click();
  } else {
    await page.goto("/orders");
  }
  await assert(page).toHaveURL("/orders");
  await assert(page.getByRole("heading")).toHaveText("Orders");
});

test("repeats a URL check instead of checking the destination", async ({ page }) => {
  await page.getByRole("link", { name: "Orders" }).click();
  await page.waitForURL("/orders");
  await assert(page).toHaveURL("/orders");
});
