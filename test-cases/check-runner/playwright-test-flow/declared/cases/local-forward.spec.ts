import { test } from "@playwright/test";
import { visitForward } from "./lib/nav";

test("local-forward", async ({ page }) => {
  await visitForward(page, "/private");
});
