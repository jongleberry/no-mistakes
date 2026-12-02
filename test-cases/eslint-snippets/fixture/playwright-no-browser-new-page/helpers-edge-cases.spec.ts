import { test } from "@playwright/test";
import { openRawPage as ambiguousOpen } from "./helpers/ambiguous-barrel";
import anonDefault from "./helpers/anon-default";
import { broken } from "./helpers/broken";
import { cyclicExport } from "./helpers/cycle-a";
import { deepHelper, shortTail } from "./helpers/deep-chain";
import { withMonitoredPage as diamondSafe } from "./helpers/diamond-barrel";
import defaultLocalDirty, {
  dirtyAndOpaque,
  dirtyThenUnanalyzable,
  opaqueAndDirty,
  "quoted-dirty" as quotedDirty,
  swapSlots,
  twoOpaque,
  twoUnanalyzable,
  unanalyzableThenDirty,
} from "./helpers/edge-cases";
import { f32, fanoutDeep } from "./helpers/fanout-deep";
import { type BrowserLike, withMonitoredPage } from "./helpers/monitored-page";
import * as monitored from "./helpers/monitored-page";
import { mutualFanout0, pairA } from "./helpers/mutual-fanout";
import reassignedDefault from "./helpers/reassigned-default";
import {
  openRawPage as shadowedDestructured,
  recurseClean as shadowedClass,
  withMonitoredPage as shadowedLet,
} from "./helpers/shadow-star";
import missingDefault from "./helpers/transitive";
import * as transitiveNs from "./helpers/transitive";
import unsupportedDefault from "./helpers/unsupported-default";

declare const dynamicKey: string;
declare const extraArgs: unknown[];
declare const getHelpers: () => typeof monitored;
declare const getHelperFn: () => (b: BrowserLike) => Promise<void>;
declare const nonImportObj: { openRawPage(b: BrowserLike): Promise<void> };

const [destructuredLocal] = [async (b: BrowserLike) => b.newContext()];
const selfA: (b: BrowserLike) => Promise<void> = selfB;
const selfB: (b: BrowserLike) => Promise<void> = selfA;
let mutableNs = monitored;
mutableNs = monitored;

test("edge-case resolved and unanalyzable helper shapes", async ({ browser }, testInfo) => {
  await defaultLocalDirty(browser);
  await anonDefault(browser);
  await quotedDirty(browser);
  await unanalyzableThenDirty(browser, dynamicKey);
  await dirtyThenUnanalyzable(browser, dynamicKey);
  await monitored["openRawPage"](browser);
  await (async function namedIife(b: BrowserLike) {
    return b.newPage();
  })(browser);
  await (async (b: BrowserLike) => b.newPage())(browser);
  // no-mistakes-disable-next-line playwright-no-browser-new-page -- intentional suppression test
  await monitored["openRawPage"](browser);

  await monitored[dynamicKey](browser);
  await getHelpers().openRawPage(browser);
  await nonImportObj.openRawPage(browser);
  await mutableNs.openRawPage(browser);
  await transitiveNs.nonExistent(browser);
  await ambiguousOpen(browser);
  await cyclicExport(browser);
  await broken(browser);
  await missingDefault(browser);
  await deepHelper(browser);
  await shortTail(browser);
  await withMonitoredPage(...extraArgs, browser);
  await destructuredLocal(browser);
  await selfB(browser);
  await getHelperFn()(browser);
  await twoUnanalyzable(browser, dynamicKey);
  await swapSlots(browser, null);
  await diamondSafe(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
  await reassignedDefault(browser);
  await shadowedLet(browser);
  await shadowedDestructured(browser);
  await (shadowedClass as unknown as (b: BrowserLike) => Promise<void>)(browser);
  await fanoutDeep(browser);
  await f32(browser);
  await mutualFanout0(browser);
  await pairA(browser, 2);
  await opaqueAndDirty(browser, browser);
  await dirtyAndOpaque(browser, browser);
  await twoOpaque(browser, browser);
  await (unsupportedDefault as unknown as (b: BrowserLike) => Promise<void>)(browser);
  await (monitored as unknown as (b: BrowserLike) => Promise<void>)(browser);
});
