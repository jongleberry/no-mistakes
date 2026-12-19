import { query } from '@example/db'

const rows = [{ table: 'a_votes', col: 'a_id' }, { table: 'b_votes', col: 'b_id' }] as const
type Key = 'a_votes' | 'b_votes'

export function find(key: Key) {
  if (key === 'b_votes') return
  const row = rows.find(r => r.table === key)
  if (!row) throw new Error()
  return query(`SELECT ${row.col} FROM ${key} LIMIT 1 ${key === 'b_votes' ? 'OFFSET 1' : ''}`)
}

export function guard(key: Key) {
  if (key === 'b_votes') return
  if (key !== 'a_votes' && key !== 'b_votes') throw new Error()
  return query(`SELECT id FROM ${key} LIMIT 1 ${key === 'b_votes' ? 'OFFSET 1' : ''}`)
}
