import { query } from '@example/db'
import sql, { type SQLStatement } from 'sql-template-strings'

export function invalidLoopAppend(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT ${id} FROM`)
  }
  return query(statement)
}

export function unresolvedLoopAppend(ids: string[], arm: SQLStatement) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(arm)
  }
  return query(statement)
}
