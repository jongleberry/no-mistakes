import { query } from '@example/db'

const first = [{ table: 'a_votes', column: 'a_id' }] as const
export const tables = [...first, { table: 'b_votes', column: 'b_id' }]
for (const { table, column } of tables) {
  query(`SELECT ${column} FROM ${table} ${table === 'a_votes' ? 'LIMIT 1' : ''}`)
}
