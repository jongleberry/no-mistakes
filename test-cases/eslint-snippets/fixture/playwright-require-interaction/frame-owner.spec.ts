import { test } from "@playwright/test";

test("clicks the selected frame owner", async ({ page }) => {
  await page.goto("/orders");
  await page.frameLocator("iframe").first().last().nth(0).owner().click();
});
