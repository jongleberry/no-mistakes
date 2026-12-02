import { test } from "@playwright/test";
import { openRawPage as ambiguousOpen } from "./helpers/ambiguous-barrel";
import { broken } from "./helpers/broken";
import { cyclicExport } from "./helpers/cycle-a";
import { deepHelper } from "./helpers/deep-chain";
import defaultLocalDirty, {
  dirtyThenUnanalyzable,
  "quoted-dirty" as quotedDirty,
  swapSlots,
  twoUnanalyzable,
  unanalyzableThenDirty,
} from "./helpers/edge-cases";
import { type BrowserLike, withMonitoredPage } from "./helpers/monitored-page";
import * as monitored from "./helpers/monitored-page";
import missingDefault from "./helpers/transitive";
import * as transitiveNs from "./helpers/transitive";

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

test("edge-case resolved and unanalyzable helper shapes", async ({ browser }) => {
  await defaultLocalDirty(browser);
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
  await withMonitoredPage(...extraArgs, browser);
  await destructuredLocal(browser);
  await selfB(browser);
  await getHelperFn()(browser);
  await twoUnanalyzable(browser, dynamicKey);
  await swapSlots(browser, null);
});
