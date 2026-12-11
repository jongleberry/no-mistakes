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

const prototype = { set slot(value: number) { equal(value, 1) } };

export function inheritedSetter() {
  for (({ __proto__: prototype, set other(next: number) {} })[`slot`] of [1]) {}
}

export function ownDataShadowsSetter() {
  for (({ __proto__: prototype, slot: 0 })[`slot`] of [1]) {}
}

export function ownGetterShadowsSetter() {
  for (({ __proto__: prototype, get slot() { return 0 } })[`slot`] of [1]) {}
}

export function nullPrototypeWrite() {
  for (({ __proto__: null, set other(next: number) {} })[`slot`] of [1]) {}
}

export function inlinePrototypeDataWrite() {
  for (({ __proto__: { slot: 0 } })[`slot`] of [1]) {}
}

export function wrappedWriteValue(key: "slot", values: number[]) {
  for ((({ get value() { equal(1, 1); return 0 }, slot: 0 })[key] as number)! of values) {}
}

export function wrappedReadTargetKey(key: "value", values: number[]) {
  for ((({ slot: 0 })[({ get value() { equal(1, 1); return "slot" } })[key]] as number) of values) {}
}

export function computedShadowedSetter(key: string) {
  for (({ __proto__: { __proto__: null, set slot(next: number) { equal(next, 1) } }, slot: 0 })[key] of [1]) {}
}

export function computedInheritedSetter(key: string) {
  for (({ __proto__: { __proto__: null, set slot(next: number) { equal(next, 1) } }, other: 0 })[key] of [1]) {}
}

export function wrappedPlainAssignment(key: "slot") {
  (({ get value() { equal(1, 1); return 0 }, slot: 0 })[key] as number) = 42;
}

export function spreadOverwritesSetter() {
  for (({ set slot(value: number) { equal(value, 1) }, ...{ slot: 0 } }).slot of [1]) {}
}
