import { test } from "@playwright/test";
import { inconsistent } from "./steps";

test("inconsistent", async ({ page }) => {
  await inconsistent(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
