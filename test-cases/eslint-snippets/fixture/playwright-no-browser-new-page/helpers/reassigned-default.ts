import type { BrowserLike } from "./monitored-page";

export default async function reassignedDefault(browser: BrowserLike): Promise<void> {
  const context = await browser.newContext();
  await context.close();
}

reassignedDefault = async (browser: BrowserLike): Promise<void> => {
  await browser.newPage();
};
