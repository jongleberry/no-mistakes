import {
  type BrowserLike,
  type PageLike,
  openRawPage,
  withMonitoredPage,
} from "./monitored-page";

export async function outerSafe(
  browser: BrowserLike,
  testInfo: unknown,
  fn: (page: PageLike) => Promise<void>,
): Promise<void> {
  await withMonitoredPage(browser, testInfo, fn);
}

export async function outerDirty(browser: BrowserLike): Promise<PageLike> {
  return openRawPage(browser);
}

export {
  openRawPage as reexportedDirty,
  withMonitoredPage as reexportedSafe,
} from "./monitored-page";
