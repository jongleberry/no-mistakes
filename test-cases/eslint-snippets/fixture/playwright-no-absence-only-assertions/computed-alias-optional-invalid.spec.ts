import * as pw from "@playwright/test";
import { test } from "@playwright/test";

const expectKey = "expect";
let reassignedExpect = pw.expect;
reassignedExpect = customExpect;

function customExpect(value: unknown) {
  return { toBeVisible: async () => value };
}

test("computed key absence-only test is still flagged", async ({ page }) => {
  await pw[expectKey](page.locator(".missing")).toBeHidden();
  await reassignedExpect(page.locator("main")).toBeVisible();
});
