import { transaction } from '@sample/database'
import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { formatReceipt, type Job } from './utils'

declare function consume(value: unknown): void

function selectCleanConditionalMember(flag: boolean) {
  const handlers = flag ? { run: formatReceipt, send: enqueue } : { run: formatReceipt, send: enqueue }
  consume(handlers.run)
}

function selectPublishingConditionalMember(flag: boolean) {
  const handlers = flag ? { run: enqueue, send: formatReceipt } : { run: formatReceipt }
  consume(handlers.run)
}

function selectMissingConditionalMember(flag: boolean) {
  const handlers = flag ? { run: formatReceipt, send: enqueue } : { send: enqueue }
  consume((handlers as { run?: unknown }).run)
}

function selectNullableConditionalMember(flag: boolean) {
  const handlers = flag ? { run: formatReceipt, send: enqueue } : null
  consume(handlers?.run)
}

async function selectAwaitedMember() {
  const handlers = { run: formatReceipt }
  consume((await handlers).run)
}

function destructuredSpreadCleanHelper(items: Job[], key: string) {
  const { send } = { ...{ send: formatReceipt } }
  const { send: afterSiblingSpread } = { send: formatReceipt, ...{ other: 1 } }
  const { send: afterComputed } = { [key]: enqueue, send: formatReceipt }
  items.forEach(send)
  items.forEach(afterSiblingSpread)
  items.forEach(afterComputed)
}

function destructuredUnknownSpreadHelper(items: Job[], options: Record<string, unknown>) {
  const { send } = { send: formatReceipt, ...options }
  items.forEach(send as (job: Job) => unknown)
}

function destructuredNestedUnknownSpreadHelper(items: Job[], options: Record<string, unknown>) {
  const { send } = { send: formatReceipt, ...{ ...options } }
  items.forEach(send as (job: Job) => unknown)
}

function destructuredPublishingHelper(items: Job[], flag: boolean) {
  const { send } = { send: flag ? enqueue : formatReceipt }
  items.forEach(send)
}

function destructuredCleanHelper(items: Job[], flag: boolean) {
  const { send } = { send: flag ? formatReceipt : () => {} }
  items.forEach(send)
}

function commaAggregatePublishingHelper(items: Job[], flag: boolean) {
  const callbacks = (0, { send: flag ? enqueue : formatReceipt })
  items.forEach(callbacks.send)
}

function commaAggregateCleanHelper(items: Job[]) {
  const callbacks = (0, { send: formatReceipt })
  items.forEach(callbacks.send)
}

function arrayLengthCleanHelper() {
  const callbacks = [enqueue]
  const spreadCallbacks = [...[], enqueue]
  consume(callbacks.length)
  consume(callbacks[1])
  consume(spreadCallbacks.length)
}

function spreadArrayWholeEscapeHelper() {
  const spreadCallbacks = [...[], enqueue]
  consume(spreadCallbacks)
}

function conditionalAliasDiamondCleanHelper(flag: boolean, other: boolean) {
  const a0 = { run: formatReceipt, send: enqueue }
  const b0 = { run: formatReceipt, send: enqueue }
  const a1 = flag ? a0 : b0
  const b1 = other ? a0 : b0
  const a2 = flag ? a1 : b1
  const b2 = other ? a1 : b1
  const a3 = flag ? a2 : b2
  const b3 = other ? a2 : b2
  const a4 = flag ? a3 : b3
  const b4 = other ? a3 : b3
  const a5 = flag ? a4 : b4
  const b5 = other ? a4 : b4
  const a6 = flag ? a5 : b5
  const b6 = other ? a5 : b5
  const a7 = flag ? a6 : b6
  const b7 = other ? a6 : b6
  const a8 = flag ? a7 : b7
  const b8 = other ? a7 : b7
  const a9 = flag ? a8 : b8
  const b9 = other ? a8 : b8
  const a10 = flag ? a9 : b9
  const b10 = other ? a9 : b9
  const a11 = flag ? a10 : b10
  const b11 = other ? a10 : b10
  const a12 = flag ? a11 : b11
  const b12 = other ? a11 : b11
  const a13 = flag ? a12 : b12
  const b13 = other ? a12 : b12
  const a14 = flag ? a13 : b13
  const b14 = other ? a13 : b13
  const a15 = flag ? a14 : b14
  const b15 = other ? a14 : b14
  const a16 = flag ? a15 : b15
  const b16 = other ? a15 : b15
  const a17 = flag ? a16 : b16
  const b17 = other ? a16 : b16
  const a18 = flag ? a17 : b17
  const b18 = other ? a17 : b17
  const a19 = flag ? a18 : b18
  const b19 = other ? a18 : b18
  const a20 = flag ? a19 : b19
  const b20 = other ? a19 : b19
  const a21 = flag ? a20 : b20
  const b21 = other ? a20 : b20
  const a22 = flag ? a21 : b21
  const b22 = other ? a21 : b21
  const a23 = flag ? a22 : b22
  const b23 = other ? a22 : b22
  const a24 = flag ? a23 : b23
  const b24 = other ? a23 : b23
  const a25 = flag ? a24 : b24
  consume(a25.run)
}

function arrayIndexPublishingHelper() {
  const callbacks = [enqueue]
  consume(callbacks[0])
}

function nestedArrayObjectPublishingHelper(items: Job[], flag: boolean) {
  const callbacks = [{ send: flag ? enqueue : formatReceipt, format: formatReceipt }]
  items.forEach(callbacks[0].send)
}

function nestedArrayObjectCleanHelper(items: Job[], flag: boolean) {
  const callbacks = [{ send: flag ? enqueue : formatReceipt, format: formatReceipt }]
  items.forEach(callbacks[0].format)
}

function spreadArrayObjectHelper(items: Job[], extra: Array<{ send: typeof enqueue }>) {
  const callbacks = [...extra, { send: enqueue }]
  items.forEach(callbacks[0].send)
}

function spreadArrayObjectCleanHelper() {
  const callbacks = [...([] as const), { send: enqueue, format: formatReceipt }]
  consume(callbacks[0].format)
}

function conditionalUnresolvedMemberHelper(
  items: Job[],
  callbacks: { send: (job: Job) => unknown },
  flag: boolean,
) {
  Array.from(items, flag ? callbacks.send : formatReceipt)
}

function nullishUnresolvedMemberHelper(
  items: Job[],
  callbacks: { send?: (job: Job) => unknown },
) {
  Array.from(items, callbacks.send ?? formatReceipt)
}

function conditionalResolvedMemberCleanHelper(items: Job[], flag: boolean) {
  const local = { send: formatReceipt }
  Array.from(items, flag ? local.send : () => {})
}

function aliasedUnresolvedMemberHelper(
  items: Job[],
  callbacks: { send: (job: Job) => unknown },
  flag: boolean,
) {
  const cb = flag ? callbacks.send : formatReceipt
  Array.from(items, cb)
}

async function awaitedUnresolvedMemberHelper(
  items: Job[],
  callbacks: { send: (job: Job) => unknown },
) {
  Array.from(items, await callbacks.send)
}

export async function destructuredInCallbackTransaction(items: Job[], flag: boolean) {
  return transaction('destructured', () => {
    const { send } = { send: flag ? enqueue : formatReceipt }
    items.forEach(send)
    const { send: cleanConditional } = { send: flag ? formatReceipt : () => {} }
    items.forEach(cleanConditional)
    const { send: cleanPlain } = { send: formatReceipt }
    items.forEach(cleanPlain)
    const { send: defaultedSend = formatReceipt } = { send: flag ? enqueue : formatReceipt }
    items.forEach(defaultedSend)
    const { send: absentDefault = flag ? enqueue : formatReceipt } = {} as { send?: typeof enqueue }
    items.forEach(absentDefault)
    const { send: cleanDefault = formatReceipt } = { send: flag ? formatReceipt : () => {} }
    items.forEach(cleanDefault)
  })
}

function shadowedOpenObjectSiblingCleanHelper(flag: boolean) {
  const box = { send: enqueue, ...(flag ? { other: formatReceipt } : {}) }
  consume(box.other)
}

function shadowedOpenObjectMatchingKeyHelper(flag: boolean) {
  const box = { send: enqueue, ...(flag ? { other: formatReceipt } : {}) }
  consume(box.send)
}

function openObjectDynamicComputedKeyHelper(key: string) {
  const box = { [key]: { send: enqueue } } as { other?: unknown }
  consume(box.other)
}

function openObjectKnownSpreadCleanHelper(items: Job[]) {
  const base = { send: formatReceipt }
  const box = { ...base }
  Array.from(items, box.send)
}

export async function memberAndConditionalHelpers(
  items: Job[],
  callbacks: { send: (job: Job) => unknown },
  extra: Array<{ send: typeof enqueue }>,
  options: Record<string, unknown>,
  key: string,
  flag: boolean,
) {
  const tx = await beginTransaction()
  selectCleanConditionalMember(flag)
  selectPublishingConditionalMember(flag)
  selectMissingConditionalMember(flag)
  selectNullableConditionalMember(flag)
  await selectAwaitedMember()
  destructuredPublishingHelper(items, flag)
  destructuredCleanHelper(items, flag)
  destructuredSpreadCleanHelper(items, key)
  destructuredUnknownSpreadHelper(items, options)
  destructuredNestedUnknownSpreadHelper(items, options)
  commaAggregatePublishingHelper(items, flag)
  commaAggregateCleanHelper(items)
  arrayLengthCleanHelper()
  spreadArrayWholeEscapeHelper()
  conditionalAliasDiamondCleanHelper(flag, !flag)
  arrayIndexPublishingHelper()
  nestedArrayObjectPublishingHelper(items, flag)
  nestedArrayObjectCleanHelper(items, flag)
  spreadArrayObjectHelper(items, extra)
  spreadArrayObjectCleanHelper()
  conditionalUnresolvedMemberHelper(items, callbacks, flag)
  nullishUnresolvedMemberHelper(items, callbacks)
  conditionalResolvedMemberCleanHelper(items, flag)
  aliasedUnresolvedMemberHelper(items, callbacks, flag)
  await awaitedUnresolvedMemberHelper(items, callbacks)
  shadowedOpenObjectSiblingCleanHelper(flag)
  shadowedOpenObjectMatchingKeyHelper(flag)
  openObjectDynamicComputedKeyHelper(key)
  openObjectKnownSpreadCleanHelper(items)
  await tx.commit()
}

export async function nestedWriteInvalidatesOneLevelAggregate() {
  const handlers: { nested: { send: unknown }; clean: { send: unknown } } = {
    nested: { send: formatReceipt },
    clean: { send: formatReceipt },
  }
  handlers.nested.send = enqueue
  const siblingClean: { nested: { send: unknown }; other: unknown } = {
    nested: { send: formatReceipt },
    other: enqueue,
  }
  siblingClean.nested.send = formatReceipt
  const data = { nested: { status: 'draft' } }
  data.nested.status = 'paid'
  const tx = await beginTransaction()
  consume(handlers.nested)
  consume(handlers.clean)
  consume(siblingClean.nested)
  consume(data.nested)
  await tx.commit()
}

export async function reassignedMutableCallbackAliasInTransaction(items: Job[]) {
  return transaction('reassigned-alias', () => {
    let send: (job: Job) => unknown = formatReceipt
    send = enqueue
    items.forEach(send)
  })
}

function optionalChainUnresolvedMemberHelper(
  items: Job[],
  options?: { send?: (job: Job) => unknown },
) {
  items.forEach(options?.send)
}

export async function optionalChainHelperInTransaction(
  items: Job[],
  options?: { send?: (job: Job) => unknown },
) {
  const tx = await beginTransaction()
  optionalChainUnresolvedMemberHelper(items, options)
  await tx.commit()
}
