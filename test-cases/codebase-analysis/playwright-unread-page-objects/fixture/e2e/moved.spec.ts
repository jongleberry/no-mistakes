import { test } from "@playwright/test";
import { openBag } from "./support/open";

test("bag", async ({ page }) => {
  await openBag(page);
});
