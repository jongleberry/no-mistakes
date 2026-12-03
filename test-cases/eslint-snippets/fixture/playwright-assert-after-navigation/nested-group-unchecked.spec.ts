import { test } from "@playwright/test";

test("requires an assertion after a nested awaited click", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await Promise.all([await page.getByRole("link", { name: "Orders" }).click()]),
  ]);
});
