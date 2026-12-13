import { test, popupEvent } from "../support";

test("popup keyboard through a stored property", async ({ page }) => {
  const popup = await page.waitForEvent(popupEvent);
  const keyboard = popup.keyboard;
  await keyboard.press("Enter");
});

test("a known popup has a keyboard", async ({ page }) => {
  const popup = await page.waitForEvent("popup");
  await popup.keyboard.press("Enter");
});
