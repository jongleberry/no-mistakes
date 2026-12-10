import { equal } from "node:assert/strict";
import { makeUnownedRunner } from "./runner-factory.mts";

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
