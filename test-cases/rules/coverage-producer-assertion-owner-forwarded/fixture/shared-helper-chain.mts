import { equal } from "node:assert/strict";

function verify() { equal(1, 1); }
function noop() {}
function invoke(callback: () => unknown) { callback(); }

// 60-helper shared chain reached by 32 distinct runner-table members.
function step60() { equal(1, 1); }
function step59() { step60(); }
function step58() { step59(); }
function step57() { step58(); }
function step56() { step57(); }
function step55() { step56(); }
function step54() { step55(); }
function step53() { step54(); }
function step52() { step53(); }
function step51() { step52(); }
function step50() { step51(); }
function step49() { step50(); }
function step48() { step49(); }
function step47() { step48(); }
function step46() { step47(); }
function step45() { step46(); }
function step44() { step45(); }
function step43() { step44(); }
function step42() { step43(); }
function step41() { step42(); }
function step40() { step41(); }
function step39() { step40(); }
function step38() { step39(); }
function step37() { step38(); }
function step36() { step37(); }
function step35() { step36(); }
function step34() { step35(); }
function step33() { step34(); }
function step32() { step33(); }
function step31() { step32(); }
function step30() { step31(); }
function step29() { step30(); }
function step28() { step29(); }
function step27() { step28(); }
function step26() { step27(); }
function step25() { step26(); }
function step24() { step25(); }
function step23() { step24(); }
function step22() { step23(); }
function step21() { step22(); }
function step20() { step21(); }
function step19() { step20(); }
function step18() { step19(); }
function step17() { step18(); }
function step16() { step17(); }
function step15() { step16(); }
function step14() { step15(); }
function step13() { step14(); }
function step12() { step13(); }
function step11() { step12(); }
function step10() { step11(); }
function step09() { step10(); }
function step08() { step09(); }
function step07() { step08(); }
function step06() { step07(); }
function step05() { step06(); }
function step04() { step05(); }
function step03() { step04(); }
function step02() { step03(); }
function step01() { step02(); }

function member01() { step01(); }
function member02() { step01(); }
function member03() { step01(); }
function member04() { step01(); }
function member05() { step01(); }
function member06() { step01(); }
function member07() { step01(); }
function member08() { step01(); }
function member09() { step01(); }
function member10() { step01(); }
function member11() { step01(); }
function member12() { step01(); }
function member13() { step01(); }
function member14() { step01(); }
function member15() { step01(); }
function member16() { step01(); }
function member17() { step01(); }
function member18() { step01(); }
function member19() { step01(); }
function member20() { step01(); }
function member21() { step01(); }
function member22() { step01(); }
function member23() { step01(); }
function member24() { step01(); }
function member25() { step01(); }
function member26() { step01(); }
function member27() { step01(); }
function member28() { step01(); }
function member29() { step01(); }
function member30() { step01(); }
function member31() { step01(); }
function member32() { step01(); }

const sharedChainTable = {
  all: [
    member01, member02, member03, member04, member05, member06, member07, member08,
    member09, member10, member11, member12, member13, member14, member15, member16,
    member17, member18, member19, member20, member21, member22, member23, member24,
    member25, member26, member27, member28, member29, member30, member31, member32,
  ],
} as const;

export function sharedChainProducer() {
  for (const runner of sharedChainTable["all"]) invoke(runner);
}

export function sharedChainDepthLimited() {
  for (const runner of sharedChainTable["all"]) invoke(runner);
}

export function sharedChainNodeLimited() {
  for (const runner of sharedChainTable["all"]) invoke(runner);
}

// Shallow member proves depthChain1 within maxDepth=4; deeper member must still hit maxDepth.
function depthChain3() { equal(1, 1); }
function depthChain2() { depthChain3(); }
function depthChain1() { depthChain2(); }
function pad1() { depthChain1(); }
function shallowMember() { depthChain1(); }
function deepMember() { pad1(); }
const depthTable = { both: [shallowMember, deepMember] } as const;
export function shallowAndDeepDepthProducer() {
  for (const runner of depthTable["both"]) invoke(runner);
}

// Distinct callback bindings on the same helper must remain distinct.
const boundOwned = invoke.bind(null, verify);
const boundUnowned = invoke.bind(null, noop);
const boundTable = { both: [boundOwned, boundUnowned] } as const;
export function distinctBoundCallbacksProducer() {
  for (const runner of boundTable["both"]) invoke(runner);
}

// Shared cycle with assertion vs without assertion vs nested runner table.
function cycleRight() { equal(1, 1); if (false) return; cycleLeft(); }
function cycleLeft() { cycleRight(); }
function cycMemberA() { cycleLeft(); }
function cycMemberB() { cycleLeft(); }
const ownedCycleTable = { both: [cycMemberA, cycMemberB] } as const;
export function cyclicOwnedSharedProducer() {
  for (const runner of ownedCycleTable["both"]) invoke(runner);
}

function emptyCycleRight() { emptyCycleLeft(); }
function emptyCycleLeft() { emptyCycleRight(); }
function emptyCycA() { emptyCycleLeft(); }
function emptyCycB() { emptyCycleLeft(); }
const emptyCycleTable = { both: [emptyCycA, emptyCycB] } as const;
export function cyclicUnownedSharedProducer() {
  for (const runner of emptyCycleTable["both"]) invoke(runner);
}

const innerOwned = { only: [verify] } as const;
function dispatchInner() {
  for (const runner of innerOwned["only"]) invoke(runner);
}
function nestStep2() { dispatchInner(); }
function nestStep1() { nestStep2(); }
function nestDiamond() { dispatchInner(); nestStep1(); }
function nestMemberA() { nestDiamond(); }
function nestMemberB() { nestDiamond(); }
const nestedChainTable = { both: [nestMemberA, nestMemberB] } as const;
export function nestedTableChainProducer() {
  for (const runner of nestedChainTable["both"]) invoke(runner);
}

function cycNestRight() { dispatchInner(); cycNestLeft(); }
function cycNestLeft() { cycNestRight(); }
function cycNestA() { cycNestLeft(); }
function cycNestB() { cycNestLeft(); }
const cyclicNestedTable = { both: [cycNestA, cycNestB] } as const;
export function cyclicNestedTableProducer() {
  for (const runner of cyclicNestedTable["both"]) invoke(runner);
}

// Shared helper with unresolved dispatch propagates uncertainty via memo.
const dynamicDispatch = Reflect.get(globalThis, "__missing_dispatch") as (() => void);
function uncertainHelper() { dynamicDispatch(); }
function uncertainA() { uncertainHelper(); }
function uncertainB() { uncertainHelper(); }
const uncertainTable = { both: [uncertainA, uncertainB] } as const;
export function uncertainSharedHelperProducer() {
  for (const runner of uncertainTable["both"]) invoke(runner);
}

// Diamond reaching a previously memoized leaf via two paths in a second member.
function sharedLeaf() { equal(1, 1); }
function branchToLeaf() { sharedLeaf(); }
function firstLeafMember() { sharedLeaf(); }
function secondLeafMember() { sharedLeaf(); branchToLeaf(); }
const seenMemoTable = { both: [firstLeafMember, secondLeafMember] } as const;
export function seenMemoHitProducer() {
  for (const runner of seenMemoTable["both"]) invoke(runner);
}

// Regression: memo replay must not take the last maxNodes slot ahead of a sibling
// dispatcher that exposes an unowned member.
function invokeDeferred(callback: () => unknown) { callback(); }
function invokeUnowned(callback: () => unknown) { callback(); }
const deferredOwned = { only: [verify] } as const;
const siblingUnowned = { only: [noop] } as const;
function aSharedDeferred() {
  for (const runner of deferredOwned["only"]) invokeDeferred(runner);
}
function padB() { aSharedDeferred(); }
function padA() { padB(); }
function lateDeferredMember() { padA(); }
function earlySiblingUnownedMember() {
  aSharedDeferred();
  for (const runner of siblingUnowned["only"]) invokeUnowned(runner);
}
const budgetRaceTable = { both: [lateDeferredMember, earlySiblingUnownedMember] } as const;
export function deferredMemberBudgetRaceProducer() {
  noop();
  for (const runner of budgetRaceTable["both"]) invoke(runner);
}

// Regression: memo hit must still suppress a deeper duplicate path to a covered dispatcher.
function invokeCovered(callback: () => unknown) { callback(); }
const coveredOwned = { only: [verify] } as const;
function covDispatchInner() {
  for (const runner of coveredOwned["only"]) invokeCovered(runner);
}
function covShared() { covDispatchInner(); }
function cPad4() { covDispatchInner(); }
function cPad3() { cPad4(); }
function cPad2() { cPad3(); }
function cPad1() { cPad2(); }
function firstCoveredMember() { covShared(); }
function secondCoveredMember() { covShared(); cPad1(); }
const coveredCutoffTable = { both: [firstCoveredMember, secondCoveredMember] } as const;
export function coveredDescendantDepthCutoffProducer() {
  for (const runner of coveredCutoffTable["both"]) invoke(runner);
}

// Regression: depth-limited walk on x->c1->c2->y->y1..y6 must not prevent bSecond
// from proving y6 through the shorter w->y path (or reporting bSecond missing when
// y6 does not assert).
function y6Owned() { equal(1, 1); }
function y5Owned() { y6Owned(); }
function y4Owned() { y5Owned(); }
function y3Owned() { y4Owned(); }
function y2Owned() { y3Owned(); }
function y1Owned() { y2Owned(); }
function yOwned() { y1Owned(); }
function c2Owned() { yOwned(); }
function c1Owned() { c2Owned(); }
function xOwned() { c1Owned(); }
function wOwned() { yOwned(); }
function aFirstOwned() { verify(); xOwned(); }
function bSecondOwned() { xOwned(); wOwned(); }
const shorterOwnedTable = { both: [aFirstOwned, bSecondOwned] } as const;
export function depthCutoffShorterPathOwned() {
  for (const runner of shorterOwnedTable["both"]) invoke(runner);
}

function y6Unowned() {}
function y5Unowned() { y6Unowned(); }
function y4Unowned() { y5Unowned(); }
function y3Unowned() { y4Unowned(); }
function y2Unowned() { y3Unowned(); }
function y1Unowned() { y2Unowned(); }
function yUnowned() { y1Unowned(); }
function c2Unowned() { yUnowned(); }
function c1Unowned() { c2Unowned(); }
function xUnowned() { c1Unowned(); }
function wUnowned() { yUnowned(); }
function aFirstUnowned() { verify(); xUnowned(); }
function bSecondUnowned() { xUnowned(); wUnowned(); }
const shorterUnownedTable = { both: [aFirstUnowned, bSecondUnowned] } as const;
export function depthCutoffShorterPathUnowned() {
  for (const runner of shorterUnownedTable["both"]) invoke(runner);
}

// Shorter path into a nested table dispatcher must keep the shallower depth.
function shortNestedDeep() {}
function shortNestedLeaf() { shortNestedDeep(); }
const shortNestedInner = { only: [shortNestedLeaf] } as const;
function shortNestedDispatch() {
  for (const runner of shortNestedInner["only"]) invoke(runner);
}
function shortNestedS2() { shortNestedDispatch(); }
function shortNestedS1() { shortNestedS2(); }
function aShortNestedShared() { shortNestedS1(); }
function qShortNestedShort() { shortNestedDispatch(); }
function zShortNestedHelper() {}
function m1ShortNested() { verify(); aShortNestedShared(); }
function m2ShortNested() {
  verify();
  aShortNestedShared();
  qShortNestedShort();
  zShortNestedHelper();
}
const shortNestedTable = { both: [m1ShortNested, m2ShortNested] } as const;
export function shorterPathNestedTableProducer() {
  zShortNestedHelper();
  for (const runner of shortNestedTable["both"]) invoke(runner);
}

// Table-free covered descendants reached via seen, deeper-than-max-hops, and over-depth paths.
function covFreeC() { equal(1, 1); }
function covFreeB() { covFreeC(); }
function covFreeA() { covFreeB(); }
function covFreeSeen() { covFreeA(); }
function covFreeMid2() { covFreeB(); covFreeC(); }
function covFreeMid1() { covFreeMid2(); }
function covFreeOver3() { covFreeC(); }
function covFreeOver2() { covFreeOver3(); }
function covFreeOver1() { covFreeOver2(); }
function covFreeM1() { covFreeA(); }
function covFreeM2() { covFreeA(); covFreeSeen(); covFreeMid1(); }
function covFreeM3() { covFreeA(); covFreeOver1(); }
function covFreeM4() { covFreeA(); }
const covFreeTable = { all: [covFreeM1, covFreeM2, covFreeM3, covFreeM4] } as const;
export function coveredTableFreePathsProducer() {
  for (const runner of covFreeTable["all"]) invoke(runner);
}
