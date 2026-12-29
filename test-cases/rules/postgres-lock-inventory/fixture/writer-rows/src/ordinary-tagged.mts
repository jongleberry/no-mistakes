import { beginTransaction, sql } from '@data-stores/psql'
import { assert } from 'example-assert'
import { findQuery, insertQuery, pageStatement, records } from './builders.mts'

export async function checked(kind) {
  await using tx = await beginTransaction()
  const { rows } = await tx(records())
  const updated = rows[0]
  assert(updated, 409, 'missing record')
  await tx(insertQuery(kind, updated.id)) // CLEAN
}

export async function page(kind, cutoff) {
  await using tx = await beginTransaction()
  const { rows } = await tx(records())
  const cursor = rows[0]!
  const upper = cursor.upper ?? cutoff
  const statement = pageStatement(kind, cursor.record_id, upper)
  await tx(statement) // CLEAN
}

export async function selected(kind) {
  await using tx = await beginTransaction()
  const { rows } = await tx(records())
  const bound = rows[0]
  const intent = rows[1]?.userId
  const id = bound?.userId ?? intent ?? null
  if (!id) throw new Error(`Missing user ${id}`)
  await tx(findQuery(id)) // CLEAN
  await tx(insertQuery(kind, id)) // CLEAN
}

export async function reused(kind) {
  await using tx = await beginTransaction()
  const { rows } = await tx(records())
  const first = rows[0]
  const second = rows[1]
  const user = first ?? second
  await tx(findQuery(user.userId)) // CLEAN
  await tx(insertQuery(kind, user.userId)) // CLEAN
}

export async function guarded(kind) {
  await using tx = await beginTransaction()
  const { rows } = await tx(records())
  const record = rows[0]
  check(record)
  await tx(insertQuery(kind, record.id)) // CLEAN
}

function check(record) {
  if (!record.id) throw new Error('missing id')
}
