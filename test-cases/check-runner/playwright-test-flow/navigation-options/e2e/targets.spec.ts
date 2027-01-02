import { expect, test } from "./fixture";
import { OrdersPage } from "./orders-page";
import { IMPORTED_FEED } from "./urls";

declare const itemId: string;
declare const dynamicUrl: string;
declare const user: { id: string } | undefined;
declare function buildUrl(): string;

const TOP_LEVEL_JSON = "/top.json";
const TOP_LEVEL_CLEAN = "/top";
let MUTABLE_TARGET = "/top.json";
const NON_STATIC_TARGET = buildUrl();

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

test("template wrapping unknown target is incomplete", async ({ page }) => {
  await page.goto(`${dynamicUrl}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("const bound template with unknown part is incomplete", async ({ page }) => {
  const wrapped = `/items/${itemId}`;
  await page.goto(wrapped);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("optional chaining in template does not false-positive as question mark", async ({ page }) => {
  await page.goto(`/users/${user?.id}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("template ending in known json suffix is proven match", async ({ page }) => {
  await page.goto(`/api/${itemId}.json`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("template with known non-matching prefix and suffix is proven clean", async ({ page }) => {
  await page.goto(`/items/${itemId}/view`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("template starting with disallowed prefix is proven match", async ({ page }) => {
  await page.goto(`/admin/${itemId}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("disallowed top-level const target", async ({ page }) => {
  await page.goto(TOP_LEVEL_JSON);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("clean top-level const target", async ({ page }) => {
  await page.goto(TOP_LEVEL_CLEAN);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("never-written top-level let target is proven", async ({ page }) => {
  await page.goto(MUTABLE_TARGET);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("top-level non-static const target is incomplete", async ({ page }) => {
  await page.goto(NON_STATIC_TARGET);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("imported const target is incomplete", async ({ page }) => {
  await page.goto(IMPORTED_FEED);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});
