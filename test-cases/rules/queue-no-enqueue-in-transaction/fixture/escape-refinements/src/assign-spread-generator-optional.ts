import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { formatReceipt, type Job } from './utils'

declare function loadPatch(): Record<string, unknown>

function* publishLater(job: Job) {
  enqueue(job)
  yield job
}

function assignConditionalClean(row: Record<string, unknown>, flag: boolean) {
  Object.assign(row, flag ? { status: 'paid' } : { status: 'pending' })
  Object.assign(row, flag && { status: 'paid' })
  Object.assign(row, (0, { status: 'paid' }))
}

function assignComputedMemberOpaque(
  row: Record<string, unknown>,
  patches: Record<string, Record<string, unknown>>,
  key: string,
) {
  Object.assign(row, patches[key])
}

function assignConditionalPublisher(row: Record<string, unknown>, flag: boolean) {
  Object.assign(row, flag ? { send: enqueue } : { status: 'pending' })
}

function assignConditionalUnresolved(row: Record<string, unknown>, flag: boolean) {
  Object.assign(row, flag ? { status: 'paid' } : loadPatch())
}

function assignDataArray() {
  Object.assign({}, [1, 2])
  Object.assign({}, [1, , 2])
}

function assignPublisherArray() {
  Object.assign({}, [enqueue])
}

function assignSpreadArray(items: unknown[]) {
  Object.assign({}, [...items])
}

function assignCallArray() {
  Object.assign({}, [loadPatch()])
}

function spreadEmptyPreservesPublisher(items: Job[], flag: boolean) {
  const callbacks = { send: flag ? enqueue : formatReceipt, ...{} }
  items.forEach(callbacks.send)
}

function spreadEmptyPreservesClean(items: Job[]) {
  const callbacks = { send: formatReceipt, ...{} }
  items.forEach(callbacks.send)
}

function spreadUnknownBeforePublisher(
  items: Job[],
  options: Record<string, unknown>,
  flag: boolean,
) {
  const callbacks = { ...options, send: flag ? enqueue : formatReceipt }
  items.forEach(callbacks.send)
}

function spreadUnknownBeforeClean(items: Job[], options: Record<string, unknown>) {
  const callbacks = { ...options, send: formatReceipt }
  items.forEach(callbacks.send)
}

function spreadUnknownAfterClean(items: Job[], options: Record<string, unknown>) {
  const callbacks = { send: formatReceipt, ...options }
  items.forEach(callbacks.send)
}

function spreadLiteralOverwriteClean(items: Job[], flag: boolean) {
  const callbacks = { send: flag ? enqueue : formatReceipt, ...{ send: formatReceipt } }
  items.forEach(callbacks.send)
}

function spreadLaterPropertyOverwriteClean(
  items: Job[],
  options: Record<string, unknown>,
  flag: boolean,
) {
  const callbacks = { send: flag ? enqueue : formatReceipt, ...options, send: formatReceipt }
  items.forEach(callbacks.send)
}

function dynamicObjectPropertyPublisher(items: Job[], key: string) {
  const callbacks = { [key]: enqueue } as { send: (job: Job) => unknown }
  items.forEach(callbacks.send)
}

function discardedGeneratorInVoidSequence(job: Job) {
  void (publishLater(job), 0)
}

function discardedGeneratorAsFinalVoidOperand(job: Job) {
  void (0, publishLater(job))
}

function discardedGeneratorDirectVoid(job: Job) {
  void publishLater(job)
}

function discardedGeneratorReturnedVoidSequence(job: Job) {
  return void (publishLater(job), 0)
}

function discardedGeneratorInConditionalSequence(job: Job, flag: boolean) {
  return (flag ? publishLater(job) : publishLater(job), 0)
}

function iteratedGenerator(job: Job) {
  for (const item of publishLater(job)) {
    void item
  }
}

function iteratedGeneratorInSequence(job: Job) {
  for (const item of (0, publishLater(job))) {
    void item
  }
}

function optionalDynamicKeyHelper(
  items: Job[],
  callbacks: Record<string, (job: Job) => unknown> | undefined,
  key: string,
) {
  Array.from(items, callbacks?.[key])
}

function optionalNestedDynamicKeyHelper(
  items: Job[],
  callbacks: Record<string, { send: (job: Job) => unknown }> | undefined,
  key: string,
) {
  Array.from(items, callbacks?.[key]?.send)
  Array.from(items, callbacks?.[key]?.['send'])
}

function optionalStaticKeyCleanHelper(items: Job[]) {
  const local: { send: (job: Job) => unknown } | undefined = { send: formatReceipt }
  Array.from(items, local?.send)
  Array.from(items, local?.['send'])
  const makeLabel: (() => string) | undefined = undefined
  Object.is(makeLabel?.(), '')
}

export async function assignSpreadGeneratorAndOptional(
  items: Job[],
  row: Record<string, unknown>,
  options: Record<string, unknown>,
  patches: Record<string, Record<string, unknown>>,
  callbacks: Record<string, (job: Job) => unknown> | undefined,
  nested: Record<string, { send: (job: Job) => unknown }> | undefined,
  key: string,
  flag: boolean,
) {
  const tx = await beginTransaction()
  assignConditionalClean(row, flag)
  assignConditionalPublisher(row, flag)
  assignConditionalUnresolved(row, flag)
  assignComputedMemberOpaque(row, patches, key)
  assignDataArray()
  assignPublisherArray()
  assignSpreadArray(items)
  assignCallArray()
  spreadEmptyPreservesPublisher(items, flag)
  spreadEmptyPreservesClean(items)
  spreadUnknownBeforePublisher(items, options, flag)
  spreadUnknownBeforeClean(items, options)
  spreadUnknownAfterClean(items, options)
  spreadLiteralOverwriteClean(items, flag)
  spreadLaterPropertyOverwriteClean(items, options, flag)
  dynamicObjectPropertyPublisher(items, key)
  discardedGeneratorInVoidSequence(items[0])
  discardedGeneratorAsFinalVoidOperand(items[0])
  discardedGeneratorDirectVoid(items[0])
  discardedGeneratorReturnedVoidSequence(items[0])
  discardedGeneratorInConditionalSequence(items[0], flag)
  iteratedGenerator(items[0])
  iteratedGeneratorInSequence(items[0])
  optionalDynamicKeyHelper(items, callbacks, key)
  optionalNestedDynamicKeyHelper(items, nested, key)
  optionalStaticKeyCleanHelper(items)
  await tx.commit()
}
