import { test } from "@playwright/test";
import { forEachRole } from "./roles";

forEachRole((role) => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  test("publish as editor", async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });
});
