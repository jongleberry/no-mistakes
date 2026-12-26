import { test } from "@playwright/test";

test("push from go", async ({ page }) => {
  await page.goto("/go");
  await page.getByRole("button", { name: "Open photo" }).click();
});

test("stay on go", async ({ page }) => {
  await page.goto("/go");
});
