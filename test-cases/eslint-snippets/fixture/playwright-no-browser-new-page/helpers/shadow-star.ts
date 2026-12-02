import type { BrowserLike } from "./monitored-page";

export let withMonitoredPage = async (browser: BrowserLike) => browser.newPage();
export const { openRawPage } = {
  openRawPage: async (browser: BrowserLike) => browser.newPage(),
};
export class recurseClean {}
export * from "./monitored-page";
