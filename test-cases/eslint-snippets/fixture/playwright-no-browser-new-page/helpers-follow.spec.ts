import { test } from "@playwright/test";
import defaultHelper, { withMonitoredPage } from "./external-helpers";
import * as externalHelpers from "./external-helpers";

interface PageLike {
  goto(url: string): Promise<void>;
  close(): Promise<void>;
}

interface ContextLike {
  newPage(): Promise<PageLike>;
  close(): Promise<void>;
}

interface BrowserLike {
  newPage(): Promise<PageLike>;
  newContext(): Promise<ContextLike>;
  [key: string]: unknown;
}

declare const unresolvedHelper: (browser: BrowserLike) => Promise<void>;
declare const opaqueInner: (browser: BrowserLike) => Promise<void>;
declare const dynamicKey: string;

const aliasedImport = withMonitoredPage;
const aliasedMember = externalHelpers.withMonitoredPage;
const nsAlias = externalHelpers;
const { withMonitoredPage: destructuredImport } = externalHelpers;
let reassignedImport = withMonitoredPage;
reassignedImport = unresolvedHelper as typeof withMonitoredPage;

async function localSafe(browser: BrowserLike): Promise<void> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.close();
  await context.close();
}

const localSafeAlias = localSafe;

async function outerSafe(browser: BrowserLike): Promise<void> {
  await localSafe(browser);
}

async function localToImported(
  browser: BrowserLike,
  testInfo: unknown,
  fn: (page: PageLike) => Promise<void>,
): Promise<void> {
  await withMonitoredPage(browser, testInfo, fn);
}

async function recurseClean(browser: BrowserLike, depth: number): Promise<void> {
  if (depth <= 0) {
    const context = await browser.newContext();
    await context.close();
    return;
  }
  await recurseClean(browser, depth - 1);
}

async function ignoreBrowserParam(label: string): Promise<string> {
  return label;
}

function overloadedSafe(browser: BrowserLike): Promise<void>;
function overloadedSafe(browser: BrowserLike, label: string): Promise<void>;
async function overloadedSafe(browser: BrowserLike, _label?: string): Promise<void> {
  const context = await browser.newContext();
  await context.close();
}

async function localDirty(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

const localDirtyArrow = async (browser: BrowserLike): Promise<PageLike> => browser.newPage();
const localDirtyAlias = localDirty;

async function outerDirty(browser: BrowserLike): Promise<PageLike> {
  return localDirty(browser);
}

async function openWithDestructuredNewPage({ newPage }: BrowserLike): Promise<PageLike> {
  return newPage();
}

async function recurseDirty(browser: BrowserLike, depth: number): Promise<PageLike> {
  if (depth <= 0) {
    return browser.newPage();
  }
  return recurseDirty(browser, depth - 1);
}

async function mutualA(browser: BrowserLike, depth: number): Promise<PageLike> {
  if (depth > 0) {
    return mutualB(browser, depth - 1);
  }
  return browser.newPage();
}

async function mutualB(browser: BrowserLike, depth: number): Promise<PageLike> {
  return mutualA(browser, depth);
}

async function withThisParam(this: unknown, browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

async function defaultParamDirty(browser: BrowserLike = {} as BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

async function openWithDynamicAccess(browser: BrowserLike, key: string): Promise<void> {
  const method = browser[key] as () => Promise<void>;
  await method();
}

async function openWithUnresolvedInner(browser: BrowserLike): Promise<void> {
  await opaqueInner(browser);
}

async function openWithRestParam(...args: [BrowserLike]): Promise<void> {
  const [browser] = args;
  await browser.newContext();
}

async function openWithArguments(_browser: BrowserLike): Promise<void> {
  const target = arguments[0] as BrowserLike;
  await target.newContext();
}

async function openWithArrayPattern([first]: unknown[]): Promise<unknown> {
  return first;
}

async function openViaCallbackParam(
  browser: BrowserLike,
  callback: (b: BrowserLike) => Promise<void>,
): Promise<void> {
  await callback(browser);
}

test("imported helpers and clean same-file helpers stay quiet", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await defaultHelper(browser);
  await externalHelpers.withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await externalHelpers["withMonitoredPage"](browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await aliasedImport(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await aliasedMember(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await nsAlias.withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await destructuredImport(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await localToImported(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await localSafe(browser);
  await localSafeAlias(browser);
  await outerSafe(browser);
  await recurseClean(browser, 2);
  await ignoreBrowserParam("ok", browser);
  await overloadedSafe(browser, "ok");
  await (async (b: BrowserLike) => {
    const context = await b.newContext();
    await context.close();
  })(browser);
});

test("dirty same-file helpers report naming the helper", async ({ browser }) => {
  await localDirty(browser);
  await localDirtyArrow(browser);
  await localDirtyAlias(browser);
  await outerDirty(browser);
  await openWithDestructuredNewPage(browser);
  await recurseDirty(browser, 2);
  await mutualA(browser, 2);
  await mutualB(browser, 2);
  await withThisParam(browser);
  await defaultParamDirty(browser);
});

test("unresolved and untraceable same-file helpers still report cannot prove", async ({
  browser,
}) => {
  await unresolvedHelper(browser);
  await withThisParam.call(null, browser);
  await externalHelpers[dynamicKey](browser);
  await reassignedImport(browser);
  await openWithDynamicAccess(browser, dynamicKey);
  await openWithUnresolvedInner(browser);
  await openWithRestParam(browser);
  await openWithArguments(browser);
  await openWithArrayPattern(browser as unknown as unknown[]);
  await openViaCallbackParam(browser, localSafe);
});
