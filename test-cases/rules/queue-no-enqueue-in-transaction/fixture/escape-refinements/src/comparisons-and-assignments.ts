import { beginTransaction } from '@sample/transactions'
import { enqueue, enqueueOther } from '@sample/jobs'
import { formatReceipt, type Job } from './utils'

declare function consume(value: unknown): void

const registry: { handler?: unknown; other?: unknown; text: string } = { text: '' }
const moduleBox: { cb?: unknown } = {}
moduleBox.cb = enqueue

function publishInHelper(job: Job) {
  return enqueue(job)
}

function compareInHelper(other: unknown) {
  return Object.is(enqueue, other)
}

export async function objectIsComparisons(other: unknown) {
  const tx = await beginTransaction()
  Object.is(enqueue, other)
  globalThis.Object.is(enqueue, enqueue)
  compareInHelper(formatReceipt)
  Object.is.bind(undefined, enqueue)
  consume(enqueue)
  await tx.commit()
}

export async function shadowedObjectIs(other: unknown) {
  const Object = { is: consume }
  const tx = await beginTransaction()
  Object.is(enqueue, other)
  await tx.commit()
}

export async function sameLineStoreAndAmbiguousCall(id: string, flag: boolean) {
  const tx = await beginTransaction()
  registry.handler = enqueue; (flag ? enqueue : enqueueOther)({ id })
  await tx.commit()
}

export async function commitInAssignmentRhs() {
  const tx = await beginTransaction()
  registry.handler = (await tx.commit(), enqueue)
}

export async function storeBeforeCommitInSequence() {
  const tx = await beginTransaction()
  registry.handler = (0, enqueue)
  registry.handler = (registry.other = enqueue, formatReceipt)
  await tx.commit()
}

export async function compoundAssignments() {
  const tx = await beginTransaction()
  registry.text += enqueue
  registry.handler ||= enqueue
  registry.handler ??= enqueue
  await tx.commit()
}

export async function plainLocalRebindingRemainsUnanalyzable(job: Job) {
  const tx = await beginTransaction()
  let send: typeof enqueue
  send = enqueue
  await tx.commit()
  await send(job)
}

export async function twoClosesInSequence() {
  const a = await beginTransaction()
  const b = await beginTransaction()
  ;(await a.commit(), await b.commit())
}

export async function helperCallInsideObjectAssign(job: Job) {
  const tx = await beginTransaction()
  Object.assign(registry, { handler: enqueue, res: publishInHelper(job) })
  await tx.commit()
}

export async function moduleLevelAggregateEscape() {
  const tx = await beginTransaction()
  consume(moduleBox)
  await tx.commit()
}

export async function writeAfterCommitStaysClean() {
  const box: { cb?: unknown } = {}
  const handlers: { nested: { send: unknown } } = { nested: { send: formatReceipt } }
  const tx = await beginTransaction()
  consume(box)
  consume(handlers.nested)
  await tx.commit()
  box.cb = enqueue
  handlers.nested.send = enqueue
}

export async function writeAfterCommitThroughHelperStaysClean() {
  const box: { cb?: unknown } = {}
  const cb = () => consume(box)
  const tx1 = await beginTransaction()
  consume(cb)
  cb()
  ;[0].forEach(cb)
  await tx1.commit()
  box.cb = enqueue
  const tx2 = await beginTransaction()
  consume(cb)
  cb()
  ;[0].forEach(cb)
  await tx2.commit()
}
