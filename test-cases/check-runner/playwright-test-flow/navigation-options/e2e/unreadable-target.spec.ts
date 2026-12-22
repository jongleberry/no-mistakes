import { expect, test } from "./fixture";

declare const dynamicUrl: string;
declare function buildUrl(): string;

test("unreadable identifier target before count and disallowed target", async ({ page }) => {
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.goto("/next");
  await expect(page.locator("h1")).toBeVisible();
  await page.goto("/data.json");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable template target before count and disallowed target", async ({ page }) => {
  await page.goto(`${dynamicUrl}`);
  await expect(page.locator("h1")).toBeVisible();
  await page.goto("/data.json");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable target before count violation", async ({ page }) => {
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.goto("/orders");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable target after disallowed target", async ({ page }) => {
  await page.goto("/data.json");
  await expect(page.locator("h1")).toBeVisible();
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("unreadable target after count violation", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("two unreadable targets record only the first as incomplete", async ({ page }) => {
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.goto(buildUrl());
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("single clean readable target stays clean", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("single unreadable target stays within navigation limit", async ({ page }) => {
  await page.goto(dynamicUrl);
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});
