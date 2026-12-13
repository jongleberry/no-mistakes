import { expect, test } from "@playwright/test";

test.describe("with positive setup", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByRole("menu")).toBeVisible();
  });

  test("covered by own describe beforeEach", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });
});

test.describe("sibling without positive setup", () => {
  test("sibling describe does not inherit another describe beforeEach", async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });
});

test("top-level test does not inherit describe beforeEach", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});

test.describe("url-only beforeEach", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page).toHaveURL("/posts/1");
  });

  test("toHaveURL in beforeEach does not count as positive UI assertion", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
  });
});

test.describe("conditional beforeEach", () => {
  if (process.env.CI) {
    test.beforeEach(async ({ page }) => {
      await expect(page.getByRole("menu")).toBeVisible();
    });
  }

  test("conditional beforeEach does not exempt absence-only test", async ({ page }) => {
    await page.goto("/posts/1");
    await expect(page.getByRole("button", { name: "Archive" })).toHaveCount(0);
  });
});
