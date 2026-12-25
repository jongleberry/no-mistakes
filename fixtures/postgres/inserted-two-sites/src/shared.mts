import sql from 'sql-template-strings'
import type { TxQuery } from '@db/client'

const EXTRA = `
WHERE active = true
  AND archived_at IS NULL`

export function sharedLock(query: TxQuery, withExtra: boolean) {
  const statement = sql`SELECT id FROM shared`
  if (withExtra) statement.append(`${EXTRA}`)
  statement.append(sql` FOR UPDATE`)
  return query(statement)
}
