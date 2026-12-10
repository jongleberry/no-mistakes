import { expect, test } from "@playwright/test";

test("loads the page", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("does not count a trial click as interaction", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click({ trial: true });
});

test("a load wait does not check or interact with the destination", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForLoadState("domcontentloaded");
});

test("a title read does not count as interaction", async ({ page }) => {
  await page.goto("/orders");
  await page.title();
});
