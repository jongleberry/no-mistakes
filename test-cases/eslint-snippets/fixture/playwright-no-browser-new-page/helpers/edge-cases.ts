import { type BrowserLike, type PageLike } from "./monitored-page";

declare const opaqueArgConsumer: (browser: BrowserLike) => Promise<void>;

async function defaultLocalDirty(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

async function quotedDirty(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

export async function unanalyzableThenDirty(
  browser: BrowserLike,
  key: string,
): Promise<PageLike> {
  const fn = browser[key] as () => Promise<void>;
  await fn();
  return browser.newPage();
}

export async function dirtyThenUnanalyzable(
  browser: BrowserLike,
  key: string,
): Promise<void> {
  await browser.newPage();
  const fn = browser[key] as () => Promise<void>;
  await fn();
}

export async function twoUnanalyzable(browser: BrowserLike, key: string): Promise<void> {
  const fn = browser[key] as () => Promise<void>;
  await fn();
  const { ...rest } = browser;
  void rest;
}

export async function swapSlots(
  first: BrowserLike | null,
  second: BrowserLike | null,
): Promise<void> {
  if (first) {
    await swapSlots(null, first);
    return;
  }
  if (second) {
    const context = await second.newContext();
    await context.close();
  }
}

export async function opaqueAndDirty(first: BrowserLike, second: BrowserLike): Promise<PageLike> {
  await opaqueArgConsumer(first);
  return second.newPage();
}

export async function dirtyAndOpaque(first: BrowserLike, second: BrowserLike): Promise<void> {
  await first.newPage();
  await opaqueArgConsumer(second);
}

export async function twoOpaque(first: BrowserLike, second: BrowserLike): Promise<void> {
  await opaqueArgConsumer(first);
  await opaqueArgConsumer(second);
}

export default defaultLocalDirty;
export { quotedDirty, quotedDirty as "quoted-dirty" };
export type { BrowserLike };
export * as nsReexport from "./monitored-page";
export type * from "./monitored-page";
