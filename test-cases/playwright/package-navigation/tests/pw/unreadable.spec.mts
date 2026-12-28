import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

test("unknown destination before a known path", async ({ page }) => {
  await navigateTo(page, process.env.DESTINATION, "/profile");
  await navigateTo(process.env.DESTINATION, "/profile");
});
