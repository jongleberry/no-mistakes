import { test } from "@playwright/test";
import { visitClick } from "./lib/nav";

test("local-action", async ({ page }) => {
  await visitClick(page, "/a");
});
