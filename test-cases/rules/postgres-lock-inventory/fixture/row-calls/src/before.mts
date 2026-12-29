import { query } from '@data-stores/psql'
import { findMembers, lock, selectRow } from './sql.mts'

function appendLock(filters) { filters.push(lock) }

export async function earlier() {
  const row = await query(selectRow())
  appendLock(row.ids)
  await query(findMembers(row.ids)) // GAP
  return row.ids
}

export async function method() {
  const row = await query(selectRow())
  row.ids.push(lock)
  await query(findMembers(row.ids)) // GAP
  return row.ids
}

export async function loop(again) {
  const row = await query(selectRow())
  while (again()) {
    await query(findMembers(row.ids)) // GAP
    appendLock(row.ids)
  }
  return row.ids
}
