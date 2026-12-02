import { expect, test } from "@playwright/test";

test("opens three pages", async ({ page }) => {
  await expect(page.getByRole("heading")).toBeVisible();
  await page.goto("/settings");
  expect(await page.getByRole("heading").isVisible()).toBe(true);
  await page.goto("/account");
  await expect(page).toHaveURL("/account");
  await page.goto("/orders");
});

test("only checks the navigation response", async ({ page }) => {
  expect(await page.goto("/orders")).not.toBeNull();
});

test("passes the navigation response to an unresolved call", async ({ page }) => {
  console.log(await page.goto("/orders"));
});

test("checks the destination after passing the response onward", async ({ page }) => {
  console.log(await page.goto("/orders"));
  await expect(page.getByRole("heading")).toHaveText("Orders");
});
