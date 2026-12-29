import { query } from '@data-stores/psql'
import { helper, selectRow } from './ack-sql.mts'

export async function methodOnly() {
  const row = await query(selectRow())
  row.options.apply()
  await query(helper(row.options)) // CLEAN
}
