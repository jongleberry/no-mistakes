import sql from 'sql-template-strings'

export function start() {
  return sql`SELECT id FROM books`
}

const shared = sql`SELECT id FROM books`
export function reused() {
  return shared
}
