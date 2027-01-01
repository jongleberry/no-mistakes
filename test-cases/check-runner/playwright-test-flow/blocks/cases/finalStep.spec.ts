import { test } from "@playwright/test";
import { finalStep } from "./steps";

test("finalStep", async ({ page }) => {
  await finalStep(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
