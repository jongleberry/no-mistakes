import { read } from '@data-stores/psql'
import sql, { type SQLStatement } from 'sql-template-strings'
import { appendCond } from './helper'

function appendPart(statement: SQLStatement, part: string): void {
  statement.append(part)
}

export function fixed() {
  const statement = sql`WITH ids AS MATERIALIZED (SELECT 1 AS id) SELECT * FROM posts`
  for (const part of [' CROSS JOIN LATERAL (SELECT 1) c', ' FOR UPDATE OF posts']) {
    appendPart(statement, part)
  }
  return read(statement)
}

export function imported(userId: string | null) {
  const statement = sql`SELECT h.id, `
  for (const alias of ['h']) appendCond(statement, alias, userId)
  statement.append(sql` FROM posts h CROSS JOIN LATERAL (SELECT 1) c`)
  return read(statement)
}

export function unknown(parts: string[]) {
  const statement = sql`SELECT * FROM posts`
  for (const part of parts) appendPart(statement, part)
  return read(statement)
}
