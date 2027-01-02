import sql from 'sql-template-strings'
import { query } from './db'

export function page(flags: boolean[]) {
  const rows = sql`SELECT l.id FROM ledger l WHERE TRUE`
  if (flags[0]) rows.append(sql` AND l.active`)
  if (flags[1]) rows.append(sql` AND l.posted`)
  if (flags[2]) rows.append(sql` AND l.verified`)
  if (flags[3]) rows.append(sql` AND l.local`)
  if (flags[4]) rows.append(sql` AND l.visible`)
  return query(rows)
}
