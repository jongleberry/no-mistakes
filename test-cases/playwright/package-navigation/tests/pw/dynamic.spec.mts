import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";
import * as navigation from "../nav.mts";
test("unknown path", async ({ page }) => {
  await navigateTo(page, process.env.DESTINATION);
  await navigation.openPage(page, "label", process.env.DESTINATION);
  await navigateTo(page, undefined);
  await navigation.openPage();
});
