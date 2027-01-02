import { test } from "@playwright/test";
import { repeat } from "./steps";

test("repeat", async ({ page }) => {
  await repeat(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
