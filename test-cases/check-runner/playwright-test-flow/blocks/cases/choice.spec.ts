import { test } from "@playwright/test";
import { choice } from "./steps";

test("choice", async ({ page }) => {
  await choice(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
