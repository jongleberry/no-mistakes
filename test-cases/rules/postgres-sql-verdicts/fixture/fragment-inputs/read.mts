import { query } from '@example/db'
import sql from 'sql-template-strings'
import { columns, source as table, page } from './parts.mjs'

query(sql`SELECT `.append(columns).append(table).append(page))
const statement = sql`SELECT `
statement.append(columns)
statement.append(sql` AS code`).append(table)
query(statement)

export function byClause(clause: string) {
  return query(`SELECT id FROM books ${clause}`)
}
