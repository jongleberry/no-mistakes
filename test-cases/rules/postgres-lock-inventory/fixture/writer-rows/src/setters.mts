import { query } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

const writers = { lock(o) { o.lock = importedLock } }
class Writer {
  constructor(o) { o.lock = importedLock }
  static apply(o) { o.lock = importedLock }
  lock(o) { o.lock = importedLock }
}

export async function methods() {
  const row = await query(selectRow())
  writers.lock(row.options)
  await query(helper(row.options)) // GAP
  const writer = new Writer(row.created)
  await query(helper(row.created)) // GAP
  writer.lock(row.instance)
  await query(helper(row.instance)) // GAP
  Writer.apply(row.static)
  await query(helper(row.static)) // GAP
  await query(helper(row.id)) // CLEAN
}

export async function computed(key, value) {
  const row = await query(selectRow())
  row.totals[key] = 1
  await query(helper(row.totals)) // CLEAN
  row.totals[key] = value
  await query(helper(row.totals)) // GAP
}
