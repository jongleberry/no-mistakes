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

test("requires an assertion after a constant-key goto", async ({ page }) => {
  const method = "goto";
  await page[method]("/orders");
});

test("tracks constant-key locator actions and URL waits", async ({ page }) => {
  const role = "getByRole";
  const action = "click";
  const wait = "waitForURL";
  await page[role]("link")[action]();
  await page[wait]("/orders");
});

test("accepts a destination assertion after constant-key navigation", async ({ page }) => {
  const method = "goto";
  await page[method]("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
});

test("does not guess a mutable computed method", async ({ page }) => {
  let method: "goto" = "goto";
  method = "goto";
  await page[method]("/orders");
});

test("tracks a same-file test.step alias", async ({ page }) => {
  const step = test.step;
  await step("navigate", async () => {
    await page.goto("/orders");
  });
});

test("tracks an escaped constant navigation key", async ({ page }) => {
  const method = `g\u006fto`;
  await page[method]("/orders");
});
