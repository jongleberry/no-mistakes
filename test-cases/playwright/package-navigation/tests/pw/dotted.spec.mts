import { test } from "@playwright/test";
import * as navigation from "../nav.mts";

test("qualified helper with a label", async ({ page }) => {
  const path = "/settings";
  await navigation.openPage(page, "account", path);
});
