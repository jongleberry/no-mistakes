import { test } from "./unconfigured-fixtures";
import { withMonitoredPage } from "./external-helpers";

interface BrowserLike {
  newPage(): Promise<void>;
  newContext(): Promise<{ close(): Promise<void> }>;
}

declare const unresolvedHelper: (browser: BrowserLike) => Promise<void>;

async function localSafe(browser: BrowserLike): Promise<void> {
  const context = await browser.newContext();
  await context.close();
}

async function localDirty(browser: BrowserLike): Promise<void> {
  await browser.newPage();
}

test("shares imported monitored page quietly", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
});

test("shares clean same-file helper quietly", async ({ browser }) => {
  await localSafe(browser);
});

test("reports when same-file helper calls browser.newPage", async ({ browser }) => {
  await localDirty(browser);
});

test("reports when non-imported helper cannot be resolved", async ({ browser }) => {
  await unresolvedHelper(browser);
});
