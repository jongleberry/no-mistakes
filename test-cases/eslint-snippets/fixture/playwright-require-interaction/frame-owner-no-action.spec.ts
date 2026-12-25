import { test } from "@playwright/test";

test("only tries a hover on the selected frame owner", async ({ page }) => {
  await page.goto("/orders");
  await page.frameLocator("iframe").first().last().nth(0).owner().hover({ trial: true });
});
