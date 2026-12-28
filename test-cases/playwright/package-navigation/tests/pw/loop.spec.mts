import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("loop", async ({ page }) => {
  for (const path of ["/profile", "/settings"]) {
    await navigateTo(page, path);
  }
});
