import { expect, test } from "@playwright/test";

test("loads @smoketest", async ({ page }) => {
  await page.goto("/almost");
  await expect(page).toHaveTitle("Almost");
});

test("smoke test", async ({ page }) => {
  await page.goto("/word");
  await expect(page).toHaveTitle("Word");
});

test.describe.serial.only("overridden tag", { tag: "@smoke", ...{ tag: "@regression" } }, () => {
  test("loads", async ({ page }) => {
    await page.goto("/regression");
  });
});
