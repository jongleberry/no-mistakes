import { test } from "@playwright/test";

test("locator chains from either page", async ({ page, context }) => {
  const popup = await context.newPage();
  const chosen = flag ? page : popup;
  const tile = chosen.locator(".tile");
  await tile.first().press("Meta+A");
  await chosen.locator(".tile").describe("tile").press("Meta+A");
  await tile.first().press("ControlOrMeta+A");
  const mixed = flag ? tile : recorder;
  await mixed.describe("tile").press("Meta+A");
});
