import { test } from "@playwright/test";
import { visit } from "atlas-tools";

test("partial", async ({ page }) => {
  await visit(page, `${base}/path`, "/private");
});
