import { test } from "@playwright/test";
import * as navigation from "../nav.mts";

test("a label can precede the path", async ({ page }) => {
  const path = "/settings";
  for (const first of ["label", "/profile"]) {
    await navigation.openPage(page, first, path);
  }
});
