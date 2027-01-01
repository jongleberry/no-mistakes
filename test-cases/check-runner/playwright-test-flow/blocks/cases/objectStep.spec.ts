import { test } from "@playwright/test";
import { objectStep } from "./steps";

test("objectStep", async ({ page }) => {
  await objectStep(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
