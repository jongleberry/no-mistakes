import { equal } from "node:assert/strict";

export function writeValue(key: "value", values: number[]) {
  for (({ get value() { equal(1, 1); return 0 }, set value(next: number) {} })[key] of values) {}
}

export function writeKey(key: "value", source: Record<string, unknown>) {
  for (({ get value() { equal(1, 1); return "" }, set value(next: string) {} })[key] in source) {}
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
