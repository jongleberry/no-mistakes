import { query } from '@example/db'
import sql from 'sql-template-strings'
import { part } from './parts.mjs'
export function run(active: boolean, page: boolean) {
  if (active) {
    const b = sql`SELECT id FROM books`
    b.append(part)
    // no-mistakes-disable-next-line postgres-no-offset: pagination allowed
    b.append(' OFFSET 1')
    if (page) b.append(' FOR UPDATE')
    return query(b)
  }
}

export function sibling(active: boolean, page: boolean) {
  if (active) {
    const b = sql`SELECT id FROM books`
    b.append(part)
    b.append(' OFFSET 2')
    if (page) b.append(' FOR UPDATE')
    return query(b)
  }
}
