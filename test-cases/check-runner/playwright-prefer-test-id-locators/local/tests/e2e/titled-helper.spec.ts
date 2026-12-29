import { test } from "@playwright/test";
import { forGroup as step } from "./roles";

test.describe("setup steps", () => {
  test.beforeEach(async ({ page }) => {
    await step("setup", async () => {
      await page.goto("/");
      await page.getByText("Publish entry").click();
    });
  });
  test("use setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});

test("publish in steps", async ({ page }) => {
  await step("open", async () => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });
  await page.getByText("Publish entry").click();
});
