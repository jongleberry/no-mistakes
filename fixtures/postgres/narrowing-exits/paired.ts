import { query } from '@example/db'

const rows = [{ table: 'a_votes', col: 'a_id' }, { table: 'b_votes', col: 'b_id' }] as const
type Key = 'a_votes' | 'b_votes'

export function read(key: Key) {
  const row = rows.find(r => r.table === key)
  if (!row) throw new Error()
  const { table, col } = row
  if (table !== 'a_votes' && table !== 'b_votes') throw new Error()
  return query(`SELECT ${col} FROM ${table} LIMIT 1 OFFSET 1`)
}
