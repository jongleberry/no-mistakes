import { expect, test } from "@playwright/test";

test.describe("home @smoke", () => {
  test("loads", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveTitle("Home");
  });
});

test.describe.serial.only("tagged option", { tag: "@smoke" }, () => {
  test("loads", async ({ page }) => {
    await page.goto("/tagged");
    await expect(page).toHaveTitle("Tagged");
  });
});

test.describe("outer", { tag: ["@slow", "@smoke"] }, () => {
  test.describe.parallel("inner", () => {
    test("loads", async ({ page }) => {
      await page.goto("/nested");
      await expect(page).toHaveTitle("Nested");
    });
  });
});

test(`checks availability @smoke`, async ({ page }) => {
  await page.goto("/status");
});

test.describe("retains the static tag", { tag: "@smoke", ...{ annotation: [] } }, () => {
  test("loads", async ({ page }) => {
    await page.goto("/static");
  });
});

const details = { tag: "@regression" };
test.describe("computes the suite tag", { tag: "@smoke", ...details }, () => {
  test("loads", async ({ page }) => {
    await page.goto("/dynamic");
  });
});

false && test.describe("skipped @smoke", () => {
  test("loads", async ({ page }) => {
    await page.goto("/skipped");
  });
});
