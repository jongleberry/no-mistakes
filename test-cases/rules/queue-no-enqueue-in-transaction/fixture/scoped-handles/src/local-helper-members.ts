import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { formatReceipt } from './local-helper-utils'

type Item = { id: string }

function queueConditionalMember(items: Item[], publish: boolean) {
  const handlers = { send: publish ? enqueue : formatReceipt }
  items.forEach(handlers.send)
}

function queueNestedMember(items: Item[]) {
  const handlers = { nested: { send: enqueue } }
  items.forEach(handlers.nested.send)
}

function formatConditionalMember(items: Item[], useReceipt: boolean) {
  const handlers = { nested: { send: useReceipt ? formatReceipt : () => {} } }
  items.forEach(handlers.nested.send)
}

function formatWrittenNestedMember(items: Item[]) {
  const handlers = { nested: { send: enqueue } }
  handlers.nested.send = formatReceipt
  items.forEach(handlers.nested.send)
}

export async function saveViaMembers(id: string, publish: boolean) {
  const tx = await beginTransaction()
  queueConditionalMember([{ id }], publish)
  queueNestedMember([{ id }])
  formatConditionalMember([{ id }], publish)
  formatWrittenNestedMember([{ id }])
  await tx.commit()
}
