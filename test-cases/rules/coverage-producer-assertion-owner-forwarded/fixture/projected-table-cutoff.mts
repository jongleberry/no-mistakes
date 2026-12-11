import { equal } from "node:assert/strict";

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
