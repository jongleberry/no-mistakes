import { test } from "@playwright/test";
import { customTest, customTest as renamed, helper } from "./named-wrappers";

test.describe("direct declaration", () => {
  customTest.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  customTest("direct declaration test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  customTest("direct declaration setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});

test.describe("renamed declaration", () => {
  renamed.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  renamed("renamed declaration test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  renamed("renamed declaration setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});
