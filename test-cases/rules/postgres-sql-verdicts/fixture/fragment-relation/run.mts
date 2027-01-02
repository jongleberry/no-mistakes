import { query } from '@example/db'
import sql from 'sql-template-strings'
import { part } from './parts.mjs'
export function run(active: boolean, page: boolean) {
  if (active) {
    const b = sql`SELECT id FROM books`
    b.append(part)
    return query(b)
  }
}

export function other(active: boolean) {
  if (active) {
    const b = sql`SELECT id FROM authors `
    b.append(part)
    return query(b)
  }
}
