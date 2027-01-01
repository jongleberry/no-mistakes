import { test } from "@playwright/test";
import { cases } from "./steps";

test("cases", async ({ page }) => {
  await cases(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
