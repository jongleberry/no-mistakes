import type { Page, Locator } from "@playwright/test";

type Pad = { keyboard: { press(key: string): void } };
declare const pad: Pad;
declare function route(run: (item: Pad | Page) => void): void;
route(item => item.keyboard.press("Meta+X"));

declare function inspect(run: (this: Page, item: Pad) => void): void;
inspect(item => item.keyboard.press("Meta+X"));

function display(source: Page, run: (item: Page) => void) {
  run(source);
}
declare const canvas: Page;
display(canvas, item => {
  item = canvas;
  item.keyboard.press("Meta+X");
});
display(canvas, item => item.keyboard.press("Meta+J"));

function button(source: Page): Locator {
  const toolbar = source.getByRole("toolbar");
  return toolbar.getByRole("button");
}
button(canvas).press("Meta+K");

const uncertain = (source: Page) => Math.random() ? source.locator("input") : pad.keyboard;
uncertain(canvas).press("Meta+X");
const unknown = (source: Pad) => source.keyboard;
unknown(pad).press("Meta+X");
