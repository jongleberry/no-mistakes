import sql from 'sql-template-strings'

export function start() {
  return sql`SELECT id FROM books`
}

const shared = sql`SELECT id FROM books`
export function reused() {
  return shared
}

export const extra = sql` OFFSET 8`
export function lookup(tags: string[] | null) {
  return sql`SELECT id FROM books WHERE tag = ANY(${tags})`
}
