import { test, type Page as Canvas, type Locator as Tile } from "@playwright/test";
import { visitRemote } from "gallery-kit";

declare function preview(run: (surface: Canvas) => Promise<void>): Promise<void>;
declare function pick(surface: Canvas): Tile;
const palette = (surface: Canvas) => surface.getByRole("list").first();

test("gallery shortcuts", async ({ page }) => {
  await page.keyboard.press("Meta+G");
  await preview(async panel => {
    await panel.keyboard.press("Meta+B");
    await panel.getByLabel("Hue").press("Shift+Meta+H");
    await panel.keyboard.press("ControlOrMeta+B");
    void panel.getByText("Unused");
  });
  await pick(page).getByTitle("Ink").press("Meta+I", { delay: 3 });
  await palette(page).press("Meta+P");
  await visitRemote(async panel => panel.keyboard.press("Meta+X"));
  const dial = { press(key: string) { return key; } };
  dial.press("Meta+X");
});
