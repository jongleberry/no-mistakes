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
  consume(callbacks.length)
  consume(callbacks[1])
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
  })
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
  arrayIndexPublishingHelper()
  nestedArrayObjectPublishingHelper(items, flag)
  nestedArrayObjectCleanHelper(items, flag)
  spreadArrayObjectHelper(items, extra)
  conditionalUnresolvedMemberHelper(items, callbacks, flag)
  nullishUnresolvedMemberHelper(items, callbacks)
  conditionalResolvedMemberCleanHelper(items, flag)
  aliasedUnresolvedMemberHelper(items, callbacks, flag)
  await awaitedUnresolvedMemberHelper(items, callbacks)
  await tx.commit()
}

export async function nestedWriteInvalidatesOneLevelAggregate() {
  const handlers: { nested: { send: unknown }; clean: { send: unknown } } = {
    nested: { send: formatReceipt },
    clean: { send: formatReceipt },
  }
  handlers.nested.send = enqueue
  const data = { nested: { status: 'draft' } }
  data.nested.status = 'paid'
  const tx = await beginTransaction()
  consume(handlers.nested)
  consume(handlers.clean)
  consume(data.nested)
  await tx.commit()
}
