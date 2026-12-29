import { query, sql } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

export async function above() {
  const row = await query(selectRow())
  row.options = importedLock
  await query(helper(row.options.lock)) // GAP
}

export async function at() {
  const row = await query(selectRow())
  row.options = importedLock
  await query(helper(row.options)) // GAP
}

export async function below() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options)) // GAP
}

export async function deep() {
  const row = await query(selectRow())
  row.a.b.lock = importedLock
  await query(helper(row.a)) // GAP
}

export async function plain() {
  const row = await query(selectRow())
  row.options.lock = 1
  await query(helper(row.options)) // CLEAN
}

export async function sibling() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.page)) // CLEAN
}

export async function computed(key) {
  const row = await query(selectRow())
  row.a.b[key] = importedLock
  await query(helper(row.a)) // GAP
}
