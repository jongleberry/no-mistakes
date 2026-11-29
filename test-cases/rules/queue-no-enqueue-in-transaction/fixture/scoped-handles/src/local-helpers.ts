import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { enqueue as enqueueViaBarrel } from './local-helper-jobs'
import { formatReceipt } from './local-helper-utils'

async function publishReceipt(id: string) {
  await enqueue({ id })
}

async function queueReceipt(id: string) {
  await publishReceipt(id)
}

function receiptLabel(id: string) {
  return id.trim()
}

export async function saveReceipt(id: string) {
  const tx = await beginTransaction()
  const label = receiptLabel(id)
  await queueReceipt(label)
  await queueChoice(label)
  queueBatch([label])
  await queueFromBarrel(label)
  labelFromBarrel(label)
  ;[1].forEach(() => void queueReceipt(label))
  ;[1].forEach(() => receiptLabel(label))
  ;[1].forEach(publishFromCallback)
  ;[1].forEach(async () => {
    await Promise.resolve()
    await queueReceipt(label)
  })
  queueImportedBatch([{ id: label }])
  queueAliasedBatch([{ id: label }])
  formatAliasedBatch([{ id: label }])
  queueWildcardBatch([{ id: label }])
  formatBatch([label])
  queueCallbackChoice([{ id: label }], label === "queue")
  queueAfterMicrotask(label)
  queueMemberBatch([{ id: label }])
  formatMemberBatch([{ id: label }])
  queueSpreadBatch([{ id: label }])
  await tx.commit()
  await queueReceipt(label)
}

async function queueChoice(id: string, custom?: typeof enqueue) {
  await (custom ?? enqueue)({ id })
}

function queueBatch(ids: string[]) {
  ids.forEach(id => { void enqueue({ id }) })
}

async function queueFromBarrel(id: string) {
  await enqueueViaBarrel({ id })
}

function labelFromBarrel(id: string) {
  return formatReceipt(id)
}

function publishFromCallback() {
  void queueReceipt("callback")
}

function queueImportedBatch(items: { id: string }[]) {
  items.forEach(enqueue)
}

function queueWildcardBatch(items: { id: string }[]) {
  items.forEach(enqueueViaBarrel)
}

function formatBatch(items: string[]) {
  items.forEach(formatReceipt)
}


function queueAliasedBatch(items: { id: string }[]) {
  const send = enqueue
  const dispatch = send
  items.forEach(dispatch)
}

function formatAliasedBatch(items: { id: string }[]) {
  const format = formatReceipt
  items.forEach(format)
}


function queueCallbackChoice(items: { id: string }[], publish: boolean) {
  items.forEach((void 0, publish ? enqueue : formatReceipt))
}

function queueAfterMicrotask(id: string) {
  return Promise.resolve().then(() => enqueue({ id }))
}


function queueMemberBatch(items: { id: string }[]) {
  const callbacks = { send: enqueue, format: formatReceipt }
  items.forEach(callbacks.send)
}

function formatMemberBatch(items: { id: string }[]) {
  const callbacks = { send: enqueue, format: formatReceipt }
  items.forEach(callbacks.format)
}

function queueSpreadBatch(items: { id: string }[]) {
  Array.from(items, ...([enqueue] as const))
}


function queueAliasedChoice(items: { id: string }[], publish: boolean) {
  const callback = publish ? enqueue : formatReceipt
  items.forEach(callback)
}

export async function saveAliasedChoice(id: string, publish: boolean) {
  const tx = await beginTransaction()
  queueAliasedChoice([{ id }], publish)
  await tx.commit()
}

function queueViaMemberAlias(items: { id: string }[]) {
  const callbacks = { send: enqueue }
  const alias = callbacks
  items.forEach(alias.send)
}

function formatViaMemberAlias(items: { id: string }[]) {
  const callbacks = { send: formatReceipt }
  const alias = callbacks
  items.forEach(alias.send)
}

export async function saveMemberAlias(id: string) {
  const tx = await beginTransaction()
  queueViaMemberAlias([{ id }])
  formatViaMemberAlias([{ id }])
  await tx.commit()
}
