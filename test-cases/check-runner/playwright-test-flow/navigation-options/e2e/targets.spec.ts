import { expect, test } from "./fixture";
import { OrdersPage } from "./orders-page";

declare const itemId: string;
declare const dynamicUrl: string;
declare function buildUrl(): string;

test("disallowed literal json target", async ({ page }) => {
  await page.goto("/data.json");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed literal query target", async ({ page }) => {
  await page.goto("/?q=x");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("clean literal target", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed no-substitution template target", async ({ page }) => {
  await page.goto(`/feed.json`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed interpolated template target", async ({ page }) => {
  await page.goto(`/items/${itemId}?q=x`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("clean interpolated template target", async ({ page }) => {
  await page.goto(`/items/${itemId}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed const alias target", async ({ page }) => {
  const target = "/export.json";
  await page.goto(target);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed const substitution in template", async ({ page }) => {
  const query = "?q=1";
  await page.goto(`/search${query}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("clean const alias target", async ({ page }) => {
  const target = "/orders";
  await page.goto(target);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed page object target", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.openJson();
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("reload has no target pattern error", async ({ page }) => {
  await page.reload();
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable variable target is incomplete when patterns set", async ({ page }) => {
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable call target is incomplete when patterns set", async ({ page }) => {
  await page.goto(buildUrl());
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});
