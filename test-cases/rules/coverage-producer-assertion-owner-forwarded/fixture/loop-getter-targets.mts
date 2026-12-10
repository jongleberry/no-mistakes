import { equal } from "node:assert/strict";

export function writeValue(key: "slot", values: number[]) {
  for (({ get value() { equal(1, 1); return 0 }, slot: 0 })[key] of values) {}
}

export function writeKey(key: "slot", source: Record<string, unknown>) {
  for (({ get value() { equal(1, 1); return "" }, slot: "" })[key] in source) {}
}

export function readTargetKey(key: "value", values: number[]) {
  for (({ slot: 0 })[({ get value() { equal(1, 1); return "slot" } })[key]] of values) {}
}

export function updateValue(key: "value") {
  ({ get value() { equal(1, 1); return 0 }, set value(next: number) {} })[key]++;
}

export function readTargetReceiver(key: "value", values: number[]) {
  for (({ get value() { equal(1, 1); return { slot: 0 } } })[key].slot of values) {}
}

export function computedSetter(key: "value") {
  for (({ set value(next: number) { equal(next, 42) }, get value() { return 0 } })[key] of [42]) {}
}

export function staticSetter() {
  for (({ set value(next: string) { equal(next, "slot") } }).value in { slot: true }) {}
}

export function writeTemplateKey() {
  for (({ set value(next: number) {}, slot: 0 })[`slo\u0074`] of [1]) {}
}

export function writeQuotedKey() {
  for (({ set value(next: number) {}, slot: 0 })["slot"] of [1]) {}
}
