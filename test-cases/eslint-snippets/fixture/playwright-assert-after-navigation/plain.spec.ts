import { expect, test } from "@playwright/test";

test("needs to assert each destination", async ({ page }) => {
  await expect(page).toHaveURL("/");
  await page.goto("/orders");
  expect(await page.getByRole("heading").isVisible()).toBe(true);
  await page.goto("/account");
  await expect(page).toHaveURL("/account");
  await page.goto("/settings");
});

test("ignores a computed key", async ({ page }) => {
  const method = "goto";
  await page[method]("/orders");
});

test("ignores a helper", async ({ page }) => {
  await page.goto("/orders");
  await openOrders(page);
});

test("a load wait does not check or interact with the destination", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForLoadState("domcontentloaded");
});

test("a title read leaves the destination unchecked", async ({ page }) => {
  await page.goto("/orders");
  await page.title();
});

test("a keyboard press leaves the destination unchecked", async ({ page }) => {
  await page.goto("/orders");
  await page.keyboard.press("Tab");
});
