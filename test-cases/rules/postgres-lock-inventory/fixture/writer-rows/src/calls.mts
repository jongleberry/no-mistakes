import { query } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

export async function assignOnly() {
  const row = await query(selectRow())
  Object.assign(row.options, { lock: importedLock })
  await query(helper(row.options)) // GAP
}

export async function callbackOnly(mutate) {
  const row = await query(selectRow())
  mutate(row)
  await query(helper(row.options)) // CLEAN
}
