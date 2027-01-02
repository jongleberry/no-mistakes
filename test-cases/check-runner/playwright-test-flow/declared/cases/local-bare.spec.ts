import { test } from "@playwright/test";
import { visitBare } from "./lib/nav";

test("local-bare", async ({ page }) => {
  await visitBare(page, "/a");
});
