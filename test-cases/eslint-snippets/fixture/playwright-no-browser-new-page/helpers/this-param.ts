import type { BrowserLike, PageLike } from "./monitored-page";

export async function withThisParam(this: unknown, browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}
