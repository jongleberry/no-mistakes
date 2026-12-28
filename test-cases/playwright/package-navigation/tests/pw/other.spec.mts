import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";
import * as other from "../nav.mts";

const path = "/settings";
async function unused(page) {
  await navigateTo(page, path);
}

test("a different receiver and route", async ({ page }) => {
  await other.openPage(page, path);
  await navigateTo(page, "/profile");
});
