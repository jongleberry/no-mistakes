import { test, test as renamedTest } from "@playwright/test";
import * as pw from "@playwright/test";
import { test as fixtureTest } from "./approved-test";

// Imported test: const alias and destructuring
const slowAlias = test.slow;
slowAlias();
const setTimeoutAlias = test.setTimeout;
setTimeoutAlias(60_000);
const { slow: destructuredSlow, setTimeout: destructuredSetTimeout } = test;
destructuredSlow();
destructuredSetTimeout(60_000);
const { slow: restSlow, ...rest } = test;
restSlow();
void rest;
const slowKey = "slow";
const setKey = "set" + "Timeout";
const { [slowKey]: computedSlow, [setKey]: computedSetTimeout } = test;
computedSlow();
computedSetTimeout(60_000);

// Renamed test import
const renamedSlow = renamedTest.slow;
renamedSlow();
const { setTimeout: renamedSetTimeout } = renamedTest;
renamedSetTimeout(60_000);

// Extended test
const extendedTest = test.extend({});
const extendedSlow = extendedTest.slow;
extendedSlow();
const { slow: extendedDestructuredSlow, setTimeout: extendedSetTimeout } = extendedTest;
extendedDestructuredSlow();
extendedSetTimeout(60_000);

// Namespace nested destructuring
const {
  test: { slow: nsSlow, setTimeout: nsSetTimeout },
} = pw;
nsSlow();
nsSetTimeout(60_000);

// registrationPackages import
const fixtureSlow = fixtureTest.slow;
fixtureSlow();
const { slow: fixtureDestructuredSlow, setTimeout: fixtureSetTimeout } = fixtureTest;
fixtureDestructuredSlow();
fixtureSetTimeout(60_000);

// Clean twins
const localObj = { slow() {}, setTimeout(_ms: number) {} };
const { slow: localSlow, setTimeout: localSetTimeout } = localObj;
localSlow();
localSetTimeout(60_000);

function shadowed(test: { slow(): void; setTimeout(ms: number): void }) {
  const s = test.slow;
  s();
  const { setTimeout: st } = test;
  st(60_000);
}
shadowed(localObj);

let reassignedSlow = test.slow;
reassignedSlow = () => {};
reassignedSlow();

const withinCap = test.setTimeout;
withinCap(10_000);
const inertSlow = test.slow;
inertSlow(false);
