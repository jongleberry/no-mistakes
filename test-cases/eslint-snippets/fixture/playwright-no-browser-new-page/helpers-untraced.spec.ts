import { test } from "./unconfigured-fixtures";
import { type BrowserLike, openRawPage, withMonitoredPage } from "./helpers/monitored-page";

declare const unresolvedHelper: (browser: BrowserLike) => Promise<void>;

test("shares monitored page quietly", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
});

test("reports when imported helper calls browser.newPage", async ({ browser }) => {
  await openRawPage(browser);
});

test("reports when helper cannot be resolved", async ({ browser }) => {
  await unresolvedHelper(browser);
});
