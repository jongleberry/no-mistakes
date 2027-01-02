import { test } from "@playwright/test";
import { visitOpaque } from "./lib/nav";

test("local-opaque", async ({ page }) => {
  await visitOpaque(page, "/a");
  await page.getByRole("link").click();
});
