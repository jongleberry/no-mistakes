import { query } from '@example/db'
import sql from 'sql-template-strings'
import { part } from './parts.mjs'
export function run(active: boolean, page: boolean) {
  if (active) {
    const b = sql`SELECT id FROM books`
    b.append(part)
    if (page) b.append(' OFFSET 1')
    return query(b)
  }
}

export function sibling(active: boolean, page: boolean) {
  if (active) {
    const b = sql`SELECT id FROM books `
    b.append(part)
    b.append(page ? ' OFFSET 2' : '')
    return query(b)
  }
}
