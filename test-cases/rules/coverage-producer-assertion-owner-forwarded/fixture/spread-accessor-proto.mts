import { equal } from 'node:assert/strict'

function verify() { equal(1, 1) }

export function spreadProtoSetterDoesNotOverwrite() {
  ({ set ['__proto__'](_next: unknown) { verify() }, ...{ __proto__: null } })['__proto__'] = 1
}

export function spreadComputedProtoOverwritesSetter() {
  ({ set ['__proto__'](_next: unknown) { verify() }, ...{ ['__proto__']: null } })['__proto__'] = 1
}

export function spreadShorthandProtoOverwritesSetter() {
  const __proto__ = null
  ;({ set ['__proto__'](_next: unknown) { verify() }, ...{ __proto__ } })['__proto__'] = 1
}

export function spreadGetterIsUncertain() {
  ({ get value() { return 0 }, ...{ get value() { verify(); return 1 } } })['value']
}

export function spreadUnusedObjectGetterIsUncertain() {
  return { ...{ get value() { verify(); return 1 } } }
}

export function spreadGetterBeforeLaterKeyIsUncertain() {
  ({ ...{ get other() { verify(); return 1 } }, value: 0 })['value']
}

export function spreadGetterStaticReadIsUncertain() {
  ({ ...{ get other() { verify(); return 1 } } }).value
}

export function spreadShadowedGetterOverwrites() {
  ({ get value() { return 0 }, ...{ get value() { verify(); return 1 }, value: 0 } })['value']
}

export function spreadSetterOnlyOverwrites() {
  ({ set value(_next: number) { verify() }, ...{ set value(_next: number) {} } })['value'] = 1
}

export function spreadPairedAccessorIsUncertain() {
  ({ set value(_next: number) {}, ...{ get value() { verify(); return 1 }, set value(_next: number) {} } })['value'] = 1
}

export function nestedSpreadGetterIsUncertain() {
  ({ get value() { return 0 }, ...{ ...{ get other() { verify(); return 1 } }, value: 0 } })['value']
}
