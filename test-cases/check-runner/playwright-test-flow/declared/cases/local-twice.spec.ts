import { test } from "@playwright/test";
import { visitTwice } from "./lib/nav";

test("local-twice", async ({ page }) => {
  await visitTwice(page, "/private");
});
