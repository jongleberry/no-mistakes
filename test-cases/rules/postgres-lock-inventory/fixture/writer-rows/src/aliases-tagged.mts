import { query, sql } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

export async function readAlias() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  const r = row
  await query(helper(r.options)) // GAP
}

export async function writeAlias() {
  const row = await query(selectRow())
  const r = row
  r.options.lock = importedLock
  await query(helper(row.options)) // GAP
}

export async function chain() {
  const row = await query(selectRow())
  const r = row
  const options = r.options
  const alias = options
  alias.settings.lock = importedLock
  const other = row
  await query(helper(other.options.settings)) // GAP
  await query(helper(other.options.settings.page)) // CLEAN
  await query(helper(other.options.page)) // CLEAN
}

export async function plain() {
  const row = await query(selectRow())
  const r = row
  const alias = r
  alias.options.lock = 1
  await query(helper(row.options)) // CLEAN
  await query(helper(r.options)) // CLEAN
}
