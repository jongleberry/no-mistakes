import { test } from "@playwright/test";
import { alternate } from "./steps";

test("alternate", async ({ page }) => {
  await alternate(page, "/last");
  await page.waitForURL("/last");
  await page.getByRole("link").click();
});
