import { test } from "@playwright/test";
import defaultHelpers, { namedHelpers, withMonitoredPage } from "./external-helpers";
import * as monitored from "./external-helpers";
import eqHelper = require("./external-helpers");

interface BrowserLike {
  newPage(): Promise<void>;
  newContext(): Promise<{ close(): Promise<void> }>;
  [key: string]: unknown;
}

declare const dynamicKey: string;
declare const extraArgs: unknown[];
declare const getHelpers: () => typeof monitored;
declare const getHelperFn: () => (b: BrowserLike) => Promise<void>;
declare const nonImportObj: { openRawPage(b: BrowserLike): Promise<void> };
declare const opaqueArgConsumer: (browser: BrowserLike) => Promise<void>;

const [destructuredLocal] = [async (b: BrowserLike) => b.newContext()];
const selfA: (b: BrowserLike) => Promise<void> = selfB;
const selfB: (b: BrowserLike) => Promise<void> = selfA;
const nsCycleA: typeof monitored = nsCycleB;
const nsCycleB: typeof monitored = nsCycleA;
const { [dynamicKey]: dynDestructured, ...restDestructured } = monitored;
const { openPage: defaultedImport = unanalyzableThenDirty } = monitored;
let mutableNs = monitored;
mutableNs = monitored;

const namedExprRecur = async function recur(browser: BrowserLike, depth: number): Promise<void> {
  if (depth <= 0) {
    const context = await browser.newContext();
    await context.close();
    return;
  }
  await recur(browser, depth - 1);
};

async function unanalyzableThenDirty(browser: BrowserLike, key: string): Promise<void> {
  const fn = browser[key] as () => Promise<void>;
  await fn();
  await browser.newPage();
}

async function dirtyThenUnanalyzable(browser: BrowserLike, key: string): Promise<void> {
  await browser.newPage();
  const fn = browser[key] as () => Promise<void>;
  await fn();
}

async function twoUnanalyzable(browser: BrowserLike, key: string): Promise<void> {
  const fn = browser[key] as () => Promise<void>;
  await fn();
  const { ...rest } = browser;
  void rest;
}

async function swapSlots(first: BrowserLike | null, second: BrowserLike | null): Promise<void> {
  if (first) {
    await swapSlots(null, first);
    return;
  }
  if (second) {
    const context = await second.newContext();
    await context.close();
  }
}

async function opaqueAndDirty(first: BrowserLike, second: BrowserLike): Promise<void> {
  await opaqueArgConsumer(first);
  await second.newPage();
}

async function dirtyAndOpaque(first: BrowserLike, second: BrowserLike): Promise<void> {
  await first.newPage();
  await opaqueArgConsumer(second);
}

async function twoOpaque(first: BrowserLike, second: BrowserLike): Promise<void> {
  await opaqueArgConsumer(first);
  await opaqueArgConsumer(second);
}

const s33 = (b: BrowserLike) => b.newContext();
const s32 = (b: BrowserLike) => s33(b);
const s31 = (b: BrowserLike) => s32(b);
const s30 = (b: BrowserLike) => s31(b);
const s29 = (b: BrowserLike) => s30(b);
const s28 = (b: BrowserLike) => s29(b);
const s27 = (b: BrowserLike) => s28(b);
const s26 = (b: BrowserLike) => s27(b);
const s25 = (b: BrowserLike) => s26(b);
const s24 = (b: BrowserLike) => s25(b);
const s23 = (b: BrowserLike) => s24(b);
const s22 = (b: BrowserLike) => s23(b);
const s21 = (b: BrowserLike) => s22(b);
const s20 = (b: BrowserLike) => s21(b);
const s19 = (b: BrowserLike) => s20(b);
const s18 = (b: BrowserLike) => s19(b);
const s17 = (b: BrowserLike) => s18(b);
const s16 = (b: BrowserLike) => s17(b);
const s15 = (b: BrowserLike) => s16(b);
const s14 = (b: BrowserLike) => s15(b);
const s13 = (b: BrowserLike) => s14(b);
const s12 = (b: BrowserLike) => s13(b);
const s11 = (b: BrowserLike) => s12(b);
const s10 = (b: BrowserLike) => s11(b);
const s9 = (b: BrowserLike) => s10(b);
const s8 = (b: BrowserLike) => s9(b);
const s7 = (b: BrowserLike) => s8(b);
const s6 = (b: BrowserLike) => s7(b);
const s5 = (b: BrowserLike) => s6(b);
const s4 = (b: BrowserLike) => s5(b);
const s3 = (b: BrowserLike) => s4(b);
const s2 = (b: BrowserLike) => s3(b);
const s1 = (b: BrowserLike) => s2(b);
const deepHelper = (b: BrowserLike) => s1(b);
const shortTail = s31;

const f33 = async (b: BrowserLike) => {
  const ctx = await b.newContext();
  await ctx.close();
};
const f32 = async (b: BrowserLike) => {
  await f33(b);
  await f33(b);
};
const f31 = async (b: BrowserLike) => {
  await f32(b);
  await f32(b);
};
const f30 = async (b: BrowserLike) => {
  await f31(b);
  await f31(b);
};
const f29 = async (b: BrowserLike) => {
  await f30(b);
  await f30(b);
};
const f28 = async (b: BrowserLike) => {
  await f29(b);
  await f29(b);
};
const f27 = async (b: BrowserLike) => {
  await f28(b);
  await f28(b);
};
const f26 = async (b: BrowserLike) => {
  await f27(b);
  await f27(b);
};
const f25 = async (b: BrowserLike) => {
  await f26(b);
  await f26(b);
};
const f24 = async (b: BrowserLike) => {
  await f25(b);
  await f25(b);
};
const f23 = async (b: BrowserLike) => {
  await f24(b);
  await f24(b);
};
const f22 = async (b: BrowserLike) => {
  await f23(b);
  await f23(b);
};
const f21 = async (b: BrowserLike) => {
  await f22(b);
  await f22(b);
};
const f20 = async (b: BrowserLike) => {
  await f21(b);
  await f21(b);
};
const f19 = async (b: BrowserLike) => {
  await f20(b);
  await f20(b);
};
const f18 = async (b: BrowserLike) => {
  await f19(b);
  await f19(b);
};
const f17 = async (b: BrowserLike) => {
  await f18(b);
  await f18(b);
};
const f16 = async (b: BrowserLike) => {
  await f17(b);
  await f17(b);
};
const f15 = async (b: BrowserLike) => {
  await f16(b);
  await f16(b);
};
const f14 = async (b: BrowserLike) => {
  await f15(b);
  await f15(b);
};
const f13 = async (b: BrowserLike) => {
  await f14(b);
  await f14(b);
};
const f12 = async (b: BrowserLike) => {
  await f13(b);
  await f13(b);
};
const f11 = async (b: BrowserLike) => {
  await f12(b);
  await f12(b);
};
const f10 = async (b: BrowserLike) => {
  await f11(b);
  await f11(b);
};
const f09 = async (b: BrowserLike) => {
  await f10(b);
  await f10(b);
};
const f08 = async (b: BrowserLike) => {
  await f09(b);
  await f09(b);
};
const f07 = async (b: BrowserLike) => {
  await f08(b);
  await f08(b);
};
const f06 = async (b: BrowserLike) => {
  await f07(b);
  await f07(b);
};
const f05 = async (b: BrowserLike) => {
  await f06(b);
  await f06(b);
};
const f04 = async (b: BrowserLike) => {
  await f05(b);
  await f05(b);
};
const f03 = async (b: BrowserLike) => {
  await f04(b);
  await f04(b);
};
const f02 = async (b: BrowserLike) => {
  await f03(b);
  await f03(b);
};
const f01 = async (b: BrowserLike) => {
  await f02(b);
  await f02(b);
};
const fanoutDeep = async (b: BrowserLike) => {
  await f01(b);
  await f01(b);
};

async function pairA(b: BrowserLike, depth: number): Promise<void> {
  if (depth <= 0) {
    const ctx = await b.newContext();
    await ctx.close();
    return;
  }
  await pairB(b, depth - 1);
  await pairB(b, depth - 1);
}

async function pairB(b: BrowserLike, depth: number): Promise<void> {
  await pairA(b, depth);
  await pairA(b, depth);
}

async function mutualFanout0(b: BrowserLike): Promise<void> {
  await m1(b);
  await m1(b);
}
async function m1(b: BrowserLike): Promise<void> {
  await m2(b);
  await m2(b);
}
async function m2(b: BrowserLike): Promise<void> {
  await m3(b);
  await m3(b);
}
async function m3(b: BrowserLike): Promise<void> {
  await m4(b);
  await m4(b);
}
async function m4(b: BrowserLike): Promise<void> {
  await m5(b);
  await m5(b);
}
async function m5(b: BrowserLike): Promise<void> {
  await m6(b);
  await m6(b);
}
async function m6(b: BrowserLike): Promise<void> {
  await m7(b);
  await m7(b);
}
async function m7(b: BrowserLike): Promise<void> {
  await m8(b);
  await m8(b);
}
async function m8(b: BrowserLike): Promise<void> {
  await mutualFanout0(b);
  await mutualFanout0(b);
}

test("edge-case single-file helper and import shapes", async ({ browser }) => {
  await unanalyzableThenDirty(browser, dynamicKey);
  await dirtyThenUnanalyzable(browser, dynamicKey);
  await (async function namedIife(b: BrowserLike) {
    return b.newPage();
  })(browser);
  await (async (b: BrowserLike) => b.newPage())(browser);
  // no-mistakes-disable-next-line playwright-no-browser-new-page -- intentional suppression test
  await unanalyzableThenDirty(browser, dynamicKey);
  await eqHelper(browser);

  await monitored[dynamicKey](browser);
  await getHelpers().openRawPage(browser);
  await nonImportObj.openRawPage(browser);
  await mutableNs.openRawPage(browser);
  await nsCycleB.openRawPage(browser);
  await dynDestructured(browser);
  await (restDestructured as unknown as (b: BrowserLike) => Promise<void>)(browser);
  await deepHelper(browser);
  await shortTail(browser);
  await withMonitoredPage(...extraArgs, browser);
  await destructuredLocal(browser);
  await selfB(browser);
  await getHelperFn()(browser);
  await twoUnanalyzable(browser, dynamicKey);
  await swapSlots(browser, null);
  await fanoutDeep(browser);
  await f32(browser);
  await mutualFanout0(browser);
  await pairA(browser, 2);
  await opaqueAndDirty(browser, browser);
  await dirtyAndOpaque(browser, browser);
  await twoOpaque(browser, browser);
  await (monitored as unknown as (b: BrowserLike) => Promise<void>)(browser);
  await namedExprRecur(browser, 2);
  await defaultedImport(browser, dynamicKey);
  await defaultHelpers.openPage(browser);
  await namedHelpers.openPage(browser);
  await namedExprRecur(...extraArgs, browser);
});

async function cleanArgsKeyHelper(b: BrowserLike, meta: { arguments: number }) {
  const metadata = { arguments: 0 };
  const { arguments: argCount } = meta;
  void metadata.arguments;
  void argCount;
  void eval;
  void Promise.resolve(eval);
  const ctx = await b.newContext();
  try {
    const page = await ctx.newPage();
    void page;
  } finally {
    await ctx.close();
  }
}

async function shorthandArgsHelper(b: BrowserLike) {
  const captured = { arguments };
  void captured;
  const ctx = await b.newContext();
  await ctx.close();
}

async function evalArgsHelper(b: BrowserLike) {
  void eval("b");
  const ctx = await b.newContext();
  await ctx.close();
}

const hopMod1 = defaultHelpers;
const hopMod2 = hopMod1;
const hopLocal1 = async (b: BrowserLike) => b.newPage();
const hopLocal2 = hopLocal1;
const hopLocal3 = hopLocal2;

test("arguments property names and multi-hop const alias chains", async ({ browser }) => {
  await cleanArgsKeyHelper(browser, { arguments: 1 });
  await shorthandArgsHelper(browser);
  await evalArgsHelper(browser);
  await hopMod2.openPage(browser);
  await hopLocal3(browser);
});
