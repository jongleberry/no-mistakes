import { test } from "@playwright/test";
import { ambientHelper } from "./helpers/ambient";
import * as barrel from "./helpers/barrel";
import { missingHelper } from "./helpers/does-not-exist";
import defaultOpenPage, {
  type BrowserLike,
  defaultParamDirty,
  ignoreBrowserParam,
  mutableHelper,
  mutualA,
  mutualB,
  openRawPage,
  openRawPageArrow,
  openWithArguments,
  openWithArrayPattern,
  openWithDestructuredNewPage,
  openWithDynamicAccess,
  openWithRestParam,
  openWithUnresolvedInner,
  overloadedSafe,
  recurseClean,
  recurseDirty,
  withMonitoredPage,
} from "./helpers/monitored-page";
import * as monitored from "./helpers/monitored-page";
import { withThisParam } from "./helpers/this-param";
import { outerDirty, outerSafe, reexportedDirty, reexportedSafe } from "./helpers/transitive";

declare const unresolvedHelper: (browser: BrowserLike) => Promise<void>;
declare const dynamicKey: string;

async function localSafe(browser: BrowserLike): Promise<void> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.close();
  await context.close();
}

const localSafeAlias = localSafe;

async function localDirty(browser: BrowserLike): Promise<void> {
  await browser.newPage();
}

const localDirtyAlias = localDirty;

test("clean imported and local helpers stay quiet", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await monitored.withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await reexportedSafe(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await barrel.withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await outerSafe(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await localSafe(browser);
  await localSafeAlias(browser);
  await recurseClean(browser, 2);
  await ignoreBrowserParam("ok", browser);
  await overloadedSafe(browser, "ok");
  await (async (b: BrowserLike) => {
    const context = await b.newContext();
    await context.close();
  })(browser);
});

test("dirty imported, transitive, and local helpers report naming the helper", async ({
  browser,
}) => {
  await openRawPage(browser);
  await openRawPageArrow(browser);
  await defaultOpenPage(browser);
  await monitored.openRawPage(browser);
  await reexportedDirty(browser);
  await barrel.openRawPage(browser);
  await outerDirty(browser);
  await localDirty(browser);
  await localDirtyAlias(browser);
  await openWithDestructuredNewPage(browser);
  await recurseDirty(browser, 2);
  await mutualA(browser, 2);
  await mutualB(browser, 2);
  await withThisParam(browser);
  await defaultParamDirty(browser);
});

test("unresolved and untraceable helpers still report cannot prove", async ({ browser }) => {
  await unresolvedHelper(browser);
  await missingHelper(browser);
  await ambientHelper(browser);
  await mutableHelper(browser);
  await withThisParam.call(null, browser);
  await openWithDynamicAccess(browser, dynamicKey);
  await openWithUnresolvedInner(browser);
  await openWithRestParam(browser);
  await openWithArguments(browser);
  await openWithArrayPattern(browser as unknown as unknown[]);
});
