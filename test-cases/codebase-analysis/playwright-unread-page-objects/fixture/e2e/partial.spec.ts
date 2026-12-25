import { test } from "@playwright/test";
import { openSettings } from "./support/open";

test("settings", async ({ page }) => {
  await openSettings(page, process.env.TAB ?? "");
});
