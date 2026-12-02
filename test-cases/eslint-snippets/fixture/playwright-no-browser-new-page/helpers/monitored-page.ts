export interface PageLike {
  goto(url: string): Promise<void>;
  close(): Promise<void>;
}

export interface ContextLike {
  newPage(): Promise<PageLike>;
  close(): Promise<void>;
}

export interface BrowserLike {
  newPage(): Promise<PageLike>;
  newContext(): Promise<ContextLike>;
  version(): string;
  [key: string]: unknown;
}

declare const opaqueInner: (browser: BrowserLike) => Promise<void>;

export async function withMonitoredPage(
  browser: BrowserLike,
  _testInfo: unknown,
  fn: (page: PageLike) => Promise<void>,
): Promise<void> {
  const context = await browser.newContext();
  const page = await context.newPage();
  try {
    await fn(page);
  } finally {
    await context.close();
  }
}

export async function openRawPage(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

export const openRawPageArrow = async (browser: BrowserLike): Promise<PageLike> =>
  browser.newPage();

export default async function defaultOpenPage(browser: BrowserLike): Promise<PageLike> {
  return browser.newPage();
}

export async function openWithDynamicAccess(browser: BrowserLike, key: string): Promise<void> {
  const method = browser[key] as () => Promise<void>;
  await method();
}

export async function openWithUnresolvedInner(browser: BrowserLike): Promise<void> {
  await opaqueInner(browser);
}

export async function openWithRestParam(...args: [BrowserLike]): Promise<void> {
  const [browser] = args;
  await browser.newContext();
}

export async function openWithArguments(_browser: BrowserLike): Promise<void> {
  const target = arguments[0] as BrowserLike;
  await target.newContext();
}

export async function openWithDestructuredNewPage({ newPage }: BrowserLike): Promise<PageLike> {
  return newPage();
}

export async function openWithArrayPattern([first]: unknown[]): Promise<unknown> {
  return first;
}

export async function recurseClean(browser: BrowserLike, depth: number): Promise<void> {
  if (depth <= 0) {
    const context = await browser.newContext();
    await context.close();
    return;
  }
  await recurseClean(browser, depth - 1);
}

export async function recurseDirty(browser: BrowserLike, depth: number): Promise<PageLike> {
  if (depth <= 0) {
    return browser.newPage();
  }
  return recurseDirty(browser, depth - 1);
}

export async function mutualA(browser: BrowserLike, depth: number): Promise<PageLike> {
  if (depth > 0) {
    return mutualB(browser, depth - 1);
  }
  return browser.newPage();
}

export async function mutualB(browser: BrowserLike, depth: number): Promise<PageLike> {
  return mutualA(browser, depth);
}

export async function ignoreBrowserParam(label: string): Promise<string> {
  return label;
}

export let mutableHelper = async (browser: BrowserLike): Promise<void> => {
  const context = await browser.newContext();
  await context.close();
};

export function overloadedSafe(browser: BrowserLike): Promise<void>;
export function overloadedSafe(browser: BrowserLike, label: string): Promise<void>;
export async function overloadedSafe(browser: BrowserLike, _label?: string): Promise<void> {
  const context = await browser.newContext();
  await context.close();
}

export async function defaultParamDirty(
  browser: BrowserLike = {} as BrowserLike,
): Promise<PageLike> {
  return browser.newPage();
}
