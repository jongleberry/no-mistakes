import { test, type Page, type Locator } from "@playwright/test";
import type { Page as PuppeteerPage } from "puppeteer";

async function submit(page: Page) {
  await page.keyboard.press("ControlOrMeta+Enter");
  await page.press("Meta+Enter", "Enter");
}

async function reassigned(page: Page, other: PuppeteerPage) {
  page = wrap(other);
  await page.keyboard.press("Meta+Enter");
  await other.keyboard.press("Meta+Enter");
}

async function loose(page: Page | FakePage, many: Page[], holder: { page: Page }) {
  await page.keyboard.press("Meta+Enter");
  await many.press("#a", "Meta+Enter");
  await holder.keyboard.press("Meta+Enter");
}

test("other receivers", async ({ browser }) => {
  const factory = makeFactory();
  const made = await factory.newPage();
  await made.keyboard.press("Meta+Enter");
  const pending = browser.newPage();
  await pending.keyboard.press("Meta+Enter");
  const context = await browser.newContext();
  await context.keyboard.press("Meta+Enter");
  await (await factory.newContext()).newPage().keyboard.press("Meta+Enter");
  const again = await (await factory.newContext()).newPage();
  await again.keyboard.press("Meta+Enter");
  const loop = await loop.newPage();
  await loop.keyboard.press("Meta+Enter");
  const first = await second.newContext();
  const second = await first.newPage();
  await second.keyboard.press("Meta+Enter");
  await (await (flag ? browser : factory).newPage()).keyboard.press("Meta+Enter");
  await (await browser?.newPage()).keyboard.press("Meta+Enter");
  let swapped = await browser.newContext();
  swapped = factory;
  const late = await swapped.newPage();
  await late.keyboard.press("Meta+Enter");
  const held = await pending;
  await held.keyboard.press("Meta+Enter");
});
