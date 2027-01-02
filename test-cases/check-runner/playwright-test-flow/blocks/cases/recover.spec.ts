import { test } from "@playwright/test";
import { recover } from "./steps";

test("recover", async ({ page }) => {
  await recover(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
