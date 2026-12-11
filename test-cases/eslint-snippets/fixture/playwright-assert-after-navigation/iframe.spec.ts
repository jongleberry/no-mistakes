import { expect, test } from "@playwright/test";

test("asserts and acts in the order frame", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.frameLocator("iframe").getByRole("heading")).toBeVisible();
  await page.frameLocator("iframe").getByRole("button").click();
});
