import { expect, test } from "@playwright/test";

const identity = <T>(callback: T) => callback;

test("reports navigation inside a wrapped step", async ({ page }) => {
  await test.step(
    "navigate",
    identity(async () => {
      await page.goto("/orders");
    }),
  );
});

test("accepts a wrapped step assertion", async ({ page }) => {
  await page.goto("/orders");
  await test.step(
    "check",
    identity(async () => {
      await expect(page.getByRole("heading")).toBeVisible();
    }),
  );
});

(require as typeof require)("@playwright/test").test("wrapped registration", async ({ page }) => {
  await page.goto("/orders");
});
