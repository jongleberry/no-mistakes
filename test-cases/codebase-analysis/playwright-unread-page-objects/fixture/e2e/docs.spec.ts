import { test } from "@playwright/test";
import { openDocs } from "./support/open";

test("docs", async ({ page }) => {
  await openDocs(page);
});
