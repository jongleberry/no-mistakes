import { expect, test } from "./fixture";

declare const flag: boolean;
declare const hasMore: boolean;
declare const routes: string[];
declare const labels: string[];

test("two branches with one navigation each stay within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  } else {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});

test("branches followed by another navigation exceed limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
  } else {
    await page.goto("/b");
    await expect(page.locator("h1")).toBeVisible();
  }
  await page.getByRole("button").click();
  await page.goto("/c");
  await expect(page.locator("h1")).toBeVisible();
});

test("early return branch plus fallback navigation stays within limit", async ({ page }) => {
  if (flag) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
    return;
  }
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("for-of loop navigation exceeds limit", async ({ page }) => {
  await page.getByRole("button").click();
  for (const route of routes) {
    await page.goto("/step");
    await expect(page.locator("h1")).toBeVisible();
  }
});

test("while loop navigation exceeds limit", async ({ page }) => {
  await page.getByRole("button").click();
  while (hasMore) {
    await page.goto("/next");
    await expect(page.locator("h1")).toBeVisible();
  }
});

test("loop without navigation stays within limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  for (const label of labels) {
    await page.getByRole("button").click();
  }
});

test("fixture operation in branch condition is incomplete", async ({ page }) => {
  if (page.url()) {
    await page.goto("/a");
    await expect(page.locator("h1")).toBeVisible();
    await page.getByRole("button").click();
  }
});
