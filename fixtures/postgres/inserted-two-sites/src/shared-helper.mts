import sql from 'sql-template-strings'
import type { TxQuery } from '@db/client'

const EXTRA = `
WHERE active = true
  AND archived_at IS NULL`

export function sharedHelperLock(query: TxQuery, withExtra: boolean) {
  const statement = sql`SELECT lock_key(1) FROM shared`
  if (withExtra) statement.append(`${EXTRA}`)
  return query(statement)
}
