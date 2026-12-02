import type { BrowserLike, PageLike } from "./monitored-page";

export async function openRawPage(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}
