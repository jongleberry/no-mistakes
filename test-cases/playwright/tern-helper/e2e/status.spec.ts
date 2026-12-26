import { test } from "@playwright/test";
import { visit } from "./visit";

test("conditional skip", async ({ page }) => {
  if (process.env.SKIP) test.skip();
  await visit(page);
});
