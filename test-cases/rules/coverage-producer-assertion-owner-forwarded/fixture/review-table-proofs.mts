import { equal } from "node:assert/strict";
import { makeDefaultBoundRunner, makeRunner, makeUnownedRunner } from "./runner-factory.mts";

function verify() {
  equal(1, 1);
}
function noop() {}
function invoke(callback: () => unknown) {
  callback();
}
function invokeAgain(callback: () => unknown) {
  callback();
}

const owned = { only: [verify] } as const;
function first() {
  for (const runner of owned["only"]) invoke(runner);
}
function second() {
  for (const runner of owned["only"]) invokeAgain(runner);
}
export function equivalentMemberProofs() {
  first();
  second();
}

const mixed = { "-1": [verify], other: [noop] } as const;
export function negativeConstantKey() {
  const key = -1;
  for (const runner of mixed[key]) invoke(runner);
}

const returned = makeUnownedRunner();
const rebound = returned.bind(null);
const reboundTable = { only: [rebound] } as const;
export function reboundFactoryRunner() {
  for (const runner of reboundTable["only"]) invoke(runner);
}

function dispatchUnowned() {
  for (const runner of mixed["other"]) invoke(runner);
}
function schedule() {
  setTimeout(dispatchUnowned, 0);
}
export function boundedTimerTable() {
  equal(1, 1);
  schedule();
}

function otherDispatch() {
  for (const runner of mixed["other"]) invoke(runner);
}
function deadOnly() {
  if (false) {
    dispatchUnowned();
    otherDispatch();
  }
}
export function boundedDeadFanout() {
  equal(1, 1);
  deadOnly();
}

function aDeepMember() {
  first();
}
function bShallowMember() {
  for (const runner of owned["only"]) invoke(runner);
}
const paths = { both: [aDeepMember, bShallowMember], deep: [aDeepMember] } as const;
export function shallowerMemberProof() {
  for (const runner of paths["both"]) invoke(runner);
}
export function tooDeepMemberProof() {
  for (const runner of paths["deep"]) invoke(runner);
}

let recurse = true;
function recursiveMember() {
  if (recurse) {
    recurse = false;
    for (const runner of cyclic["unowned"]) invoke(runner);
  }
}
let recurseWithOwner = true;
function groundedMember() {
  if (recurseWithOwner) {
    recurseWithOwner = false;
    for (const runner of cyclic["grounded"]) invoke(runner);
  }
  equal(1, 1);
}
const cyclic = { unowned: [recursiveMember], grounded: [groundedMember] } as const;
export function recursiveTable() {
  for (const runner of cyclic["unowned"]) invoke(runner);
}
export function groundedRecursiveTable() {
  for (const runner of cyclic["grounded"]) invoke(runner);
}

function verifyAnother() {
  equal(2, 2);
}
const partial = (Date.now() > 0 ? verify : verifyAnother) ?? noop;
const alternatives = { uncertain: [partial], mixed: [partial, noop] } as const;
export function partiallyResolvedMember() {
  for (const runner of alternatives["uncertain"]) invoke(runner);
}
export function partiallyResolvedWithUnownedMember() {
  for (const runner of alternatives["mixed"]) invoke(runner);
}

export function sharedOrdinaryAndRequiredVisit() {
  verify();
  for (const runner of owned["only"]) invoke(runner);
}

const templateTable = { verified: [verify], other: [noop] } as const;
export function templateLookup() {
  for (const runner of templateTable[`oth\u0065r`]) invoke(runner);
  equal(1, 1);
}
const quotedTable = { verified: [verify], other: [noop] } as const;
export function quotedLookup() {
  for (const runner of quotedTable["other"]) invoke(runner);
  equal(1, 1);
}

const emptySiblingRows = { disabled: [], active: [noop] } as const;
export function fixedEmptyRow() {
  for (const runner of emptySiblingRows["disabled"]) invoke(runner);
  equal(1, 1);
}
export function dynamicMixedRows(key: keyof typeof emptySiblingRows) {
  for (const runner of emptySiblingRows[key]) invoke(runner);
  equal(1, 1);
}

function dispatchEmptyRow() {
  for (const runner of emptySiblingRows["disabled"]) invoke(runner);
}
export function boundedEmptyRow() {
  equal(1, 1);
  dispatchEmptyRow();
}
function dispatchActiveRow() {
  for (const runner of emptySiblingRows["active"]) invoke(runner);
}
export function boundedActiveRow() {
  equal(1, 1);
  dispatchActiveRow();
}

export function unknownFactoryBinding() {
  makeDefaultBoundRunner()(verify);
}

export function knownFactoryBinding() {
  makeRunner()(verify);
}

function scopedDispatch() {
  for (const runner of mixed["other"]) invoke(runner);
}
function scopedMiddle() {
  scopedDispatch();
}
export function scopedProducer() {
  scopedMiddle();
}
function disconnectedMiddle() {
  scopedDispatch();
}
export function disconnectedEntry() {
  disconnectedMiddle();
}
