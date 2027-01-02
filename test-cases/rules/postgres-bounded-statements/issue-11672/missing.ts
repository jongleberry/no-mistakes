import type { Query } from './absent'
import sql from 'sql-template-strings'

export function unresolved(r: { query: Query; k: string }) {
  const { k } = r
  return r.query(sql`SELECT ${k}`)
}
