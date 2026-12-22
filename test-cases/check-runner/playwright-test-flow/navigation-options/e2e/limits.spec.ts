import { expect, test } from "./fixture";
import { OrdersPage } from "./orders-page";

test.beforeEach(async ({ page }) => {
  await page.goto("/session");
  await expect(page.locator("h1")).toBeVisible();
});

test("two sequential navigations exceed limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
});

test("single navigation stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("goto plus reload exceeds limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  await page.reload();
  await expect(page.locator("h1")).toBeVisible();
});

test("goto plus link click stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("link").click();
  await expect(page.locator("h1")).toBeVisible();
});

test("page object navigation plus goto exceeds limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.open();
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
});

test("single page object navigation stays within limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.open();
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("goto plus popup goto exceeds limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  const popup = await page.waitForEvent("popup");
  await popup.goto("/b");
  await expect(popup.locator("h1")).toBeVisible();
});
