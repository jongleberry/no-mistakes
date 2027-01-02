import sql from 'sql-template-strings'

export const page = 'SELECT id FROM books OFFSET 3'
export const shared = sql`SELECT id FROM books`

export function choose(filter: { id: number } | { title: string }) {
  if ('id' in filter) return sql`SELECT id FROM books WHERE id = ${filter.id}`
  return sql`SELECT id FROM books WHERE title = ${filter.title} OFFSET 2`
}

export function byKeys(rows: { key: number }[], more: boolean) {
  const q = sql`SELECT id FROM books WHERE id = ANY(${rows.map(row => row.key ?? null)})`
  if (more) q.append(sql` OFFSET 4`)
  return q
}

export const number = 123
export function before(date: Date) {
  return sql`SELECT id FROM books WHERE created < ${date} OFFSET 6`
}
