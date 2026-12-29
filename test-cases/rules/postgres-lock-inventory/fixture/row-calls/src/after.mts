import { query } from '@data-stores/psql'
import { findMembers, lock, selectRow } from './sql.mts'

function appendLock(filters) { filters.push(lock) }

export async function earlier() {
  const row = await query(selectRow())
  const filters = [...row.ids]
  appendLock(filters)
  await query(findMembers(row.ids))
  return filters
}

export async function method() {
  const row = await query(selectRow())
  const filters = [...row.ids]
  filters.push(lock)
  await query(findMembers(row.ids))
  return filters
}

export async function loop(again) {
  const row = await query(selectRow())
  const filters = [...row.ids]
  while (again()) {
    await query(findMembers(row.ids))
    appendLock(filters)
  }
  return filters
}
