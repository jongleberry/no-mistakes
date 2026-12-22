import { expect, test } from "./fixture";
import { OrdersPage } from "./orders-page";

declare function readStatus(): Promise<string>;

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

test("expect page between two gotos exceeds limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page).toHaveURL(/\/a/);
  await page.getByRole("button").click();
  await page.goto("/b");
  await expect(page).toHaveURL(/\/b/);
});

test("expect page after single goto stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page).toHaveURL(/\/a/);
  await page.getByRole("button").click();
});

test("expect soft and poll with popup exceeds limit", async ({ page }) => {
  await page.goto("/a");
  await expect.soft(page).not.toHaveURL(/\/error/);
  await page.getByRole("button").click();
  const popup = await page.waitForEvent("popup");
  await popup.goto("/b");
  await expect.soft(popup).toHaveURL(/\/b/);
  await expect.poll(readStatus).toBe("ok");
});

test("expect soft with popup stays within limit", async ({ page }) => {
  const popup = await page.waitForEvent("popup");
  await popup.goto("/b");
  await expect.soft(popup).toHaveURL(/\/b/);
  await popup.getByRole("button").click();
});

test("method returning popup exceeds limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await page.goto("/a");
  await expect(page).toHaveURL(/\/a/);
  await page.getByRole("button").click();
  const popup = await orders.openPreview();
  await popup.goto("/b");
  await expect(popup).toHaveURL(/\/b/);
});

test("method returning popup stays within limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  const popup = await orders.openPreview();
  await popup.goto("/b");
  await expect(popup).toHaveURL(/\/b/);
  await popup.getByRole("button").click();
});

test("method returning this page exceeds limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  const same = await orders.getPage();
  await same.goto("/a");
  await expect(same).toHaveURL(/\/a/);
  await same.getByRole("button").click();
  await same.goto("/b");
  await expect(same).toHaveURL(/\/b/);
});

test("method returning this page stays within limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  const same = await orders.getPage();
  await same.goto("/a");
  await expect(same).toHaveURL(/\/a/);
  await same.getByRole("button").click();
});

test("method returning different pages on branches is incomplete", async ({ page }) => {
  const orders = new OrdersPage(page);
  const target = await orders.openMaybePopup();
  await target.goto("/a");
  await expect(target).toHaveURL(/\/a/);
  await target.getByRole("button").click();
});

test("class field page alias exceeds limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.p.goto("/a");
  await expect(orders.p).toHaveURL(/\/a/);
  await orders.p.getByRole("button").click();
  await orders.p.goto("/b");
  await expect(orders.p).toHaveURL(/\/b/);
});

test("class field page alias stays within limit", async ({ page }) => {
  const orders = new OrdersPage(page);
  await orders.p.goto("/a");
  await expect(orders.p).toHaveURL(/\/a/);
  await orders.p.getByRole("button").click();
});
