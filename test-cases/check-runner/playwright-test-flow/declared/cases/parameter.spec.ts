import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("parameter", async ({ page, visit }) => {
  await visit(page, "/private");
});
