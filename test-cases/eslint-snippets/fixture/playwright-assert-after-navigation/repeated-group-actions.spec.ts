import { expect, test } from "@playwright/test";

test("requires a destination assertion after the second awaited click", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/one"),
    await page.getByRole("link", { name: "One" }).click(),
    await page.getByRole("link", { name: "Two" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/two");
});

test("settles both awaited clicks when each destination is asserted", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/one"),
    page.waitForURL("/two"),
    await page.getByRole("link", { name: "One" }).click(),
    await expect(page.getByRole("heading")).toBeVisible(),
    await page.getByRole("link", { name: "Two" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/two");
});

test("checks navigation promises contributed by nested literal spreads", async ({ page }) => {
  await Promise.all([...[[null], ...[page.goto("/orders")]]]);
});

test("preserves explicit await ordering within literal spreads", async ({ page }) => {
  await Promise.all([...[await page.goto("/orders")], await expect(page).toHaveTitle("Orders")]);
});

test("a concurrent assertion from a literal spread cannot satisfy a concurrent navigation", async ({
  page,
}) => {
  await Promise.all([...[[null], page.goto("/orders"), ...[expect(page).toHaveTitle("Orders")]]]);
});

test("keeps the second click when a URL wait occurs between the two clicks", async ({ page }) => {
  await Promise.all([
    await page.getByRole("link", { name: "One" }).click(),
    page.waitForURL("/one"),
    await page.getByRole("link", { name: "Two" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/two");
});

test("requires a web-first assertion after an explicitly awaited spread member", async ({
  page,
}) => {
  await Promise.all([...[await page.goto("/orders")]]);
});

test("requires an assertion after navigation in a constructor operand", async ({ page }) => {
  const responses = new Map([["orders", await page.goto("/orders")]]);
  void responses;
});

test("accepts an assertion after navigation in a constructor operand", async ({ page }) => {
  const responses = new Map([["orders", await page.goto("/orders")]]);
  void responses;
  await expect(page.getByRole("heading")).toBeVisible();
});

test("accepts a constant computed web-first matcher", async ({ page }) => {
  const matcher = "toBeVisible";
  await page.goto("/orders");
  await expect(page.getByRole("heading"))[matcher]();
});
