import type { BrowserLike } from "./monitored-page";

export default async (browser: BrowserLike) => browser.newPage();
