import { test } from "@playwright/test";
import { phases } from "./steps";

test("phases", async ({ page }) => {
  await phases(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
