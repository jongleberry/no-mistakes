import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("indexed", async ({ page }) => {
  await desk.visit(page, "/public", "/private");
});
