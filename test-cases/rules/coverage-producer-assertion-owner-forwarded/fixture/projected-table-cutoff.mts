import { equal } from "node:assert/strict";
import { spawnSync } from "node:child_process";

function invoke(callback: () => void) {
  callback();
}

function noop() {}
const runners = { only: [noop] } as const;

function dispatch() {
  for (const runner of runners["only"]) invoke(runner);
}

function forward(callback: () => void) {
  callback();
}

export function assertedForward() {
  equal(1, 1);
  forward(dispatch);
}

export function unknownForward(callback: () => void) {
  forward(callback);
}

const contractRunners = { only: [noop] } as const;
function contractDispatch() {
  for (const runner of contractRunners["only"]) invoke(runner);
}
function contractOwner() {
  contractDispatch();
}
function contractForward(run: typeof spawnSync) {
  run("checks");
}
export function assertedContractForward() {
  equal(1, 1);
  contractForward(spawnSync);
}
export function unknownContractForward(run: typeof spawnSync) {
  contractForward(run);
}
