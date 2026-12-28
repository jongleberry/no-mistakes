import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

const path = "/settings";
test("module constant", async ({ page }) => {
  await navigateTo(page, path);
});
