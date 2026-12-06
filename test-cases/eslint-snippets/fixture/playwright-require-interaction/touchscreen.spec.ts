import { test } from "@playwright/test";
import { tapScreen } from "./screen";

test("taps through the touchscreen", async ({ page }) => {
  await page.goto("/");
  await page.touchscreen.tap(1, 1);
});

test("passes wrapped touchscreen to an imported helper", async ({ page }) => {
  await page.goto("/");
  await tapScreen({ touchscreen: page.touchscreen });
});
