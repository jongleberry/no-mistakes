import { test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click();
});

test("skips a helper", async ({ page }) => {
  await page.goto("/orders");
  await filterOrders(page);
});

test("skips computed options", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click({ ["trial"]: true });
});

test("accepts an action that is explicitly live", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click({ trial: false });
});

test("accepts a keyboard press as an interaction", async ({ page }) => {
  await page.goto("/orders");
  await page.keyboard.press("Tab");
});
