import { test } from "@playwright/test";
import { customTest } from "./fixture";
import { forGroup } from "./roles";

forGroup("editor", (role) => {
  test("publish natively", async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  customTest("publish with fixture", async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });
});
