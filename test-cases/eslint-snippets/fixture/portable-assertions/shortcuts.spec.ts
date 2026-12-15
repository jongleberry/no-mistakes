import { test as scenario } from "@playwright/test";

scenario("duplicate a tile", async ({ page: canvas }) => {
  await canvas.keyboard.press("Meta+D");
  await canvas.getByLabel("Palette").press("Alt+Meta+D", { delay: 25 });
  const tile = canvas.locator(".tile");
  await tile.press(`Meta+Shift+K`);
  await canvas.press("#grid", "Meta+K");
  await canvas.keyboard.press("ControlOrMeta+D");
  await tile.press("Alt+ControlOrMeta+D");
  await tile.press("Meta");
  await tile.press("SomeMeta+D");
  await tile.press("Meta+" + key);
  await tile.press(`Meta+${key}`);
  await canvas.keyboard.type("Meta+D");
  await recorder.press("Meta+D");
  // no-mistakes-disable-next-line playwright-no-meta-chord
  await tile.press("Meta+L");
  const mixed = native ? tile : recorder;
  await mixed.press("Meta+M");
  await (native ? recorder : tile).press("Meta+M");
  const keys = canvas.keyboard;
  await keys.press("Meta+U");
});
(0, recorder.press)("Meta+Z");
