import { test } from "@playwright/test";

test("conditional pages", async ({ page, context }) => {
  const popup = await context.newPage();
  const chosen = flag ? page : popup;
  await chosen.keyboard.press("Meta+A");
  await chosen.locator(".tile").press("Meta+B");
  const nested = flag ? (other ? page : popup) : popup;
  await nested.keyboard.press("Meta+N");
  const mixed = flag ? page : recorder;
  await mixed.keyboard.press("Meta+C");
  await mixed.locator(".tile").press("Meta+D");
  const unknown = flag ? recorder : unknownPage;
  await unknown.keyboard.press("Meta+E");
  await unknown.locator(".tile").press("Meta+F");
  const portable = flag ? page : popup;
  await portable.keyboard.press("ControlOrMeta+G");
  await portable.locator(".tile").press("Meta");
});
