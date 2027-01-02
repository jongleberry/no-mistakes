import { read } from '@data-stores/psql'
import sql, { type SQLStatement } from 'sql-template-strings'

let saved: SQLStatement

function keep(statement: SQLStatement): void {
  saved = statement
  statement.append(sql` FOR UPDATE`)
}

function extend(statement: SQLStatement): SQLStatement {
  statement.append(sql` FOR SHARE`)
  return statement
}

export function retained() {
  const statement = sql`SELECT * FROM posts`
  keep(statement)
  return read(statement)
}

export function returned() {
  const statement = sql`SELECT * FROM posts`
  return read(extend(statement))
}
