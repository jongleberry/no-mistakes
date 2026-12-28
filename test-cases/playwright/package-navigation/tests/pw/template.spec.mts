import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("template", async ({ page }) => {
  const section = "settings";
  await navigateTo(page, `/${section}`);
});
