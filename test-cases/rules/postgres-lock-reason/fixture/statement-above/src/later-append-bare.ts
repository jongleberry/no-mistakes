import { query } from '@app/db'
import sql from 'sql-template-strings'

export function run(id: string) {
  const statement = sql`
    SELECT id FROM refunds WHERE id = ${id}`
  statement.append(sql` FOR UPDATE`)
  return query(statement)
}
