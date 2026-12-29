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

type Swatch = Locator;
function chip(view: Page): Swatch {
  return view.getByLabel("Amber");
}
function sample(view: Page): import("@playwright/test").Locator {
  return view.locator(".sample");
}
const lastChip = (view: Page): Readonly<Locator> => view.getByRole("option").last();
chip(canvas).press("Meta+A");
sample(canvas).press("Meta+S");
lastChip(canvas).press("Meta+L");
chip(canvas).press("ControlOrMeta+A");

declare function opaque(view: Page): Swatch;
opaque(canvas).press("Meta+X");
const keypad = (source: Pad): Pad["keyboard"] => source.keyboard;
keypad(pad).press("Meta+X");
