import sql, { type SQLStatement } from 'sql-template-strings'

export function wrap(part: SQLStatement) {
  return sql`SELECT id FROM books `.append(part)
}

const pages = { first: ' LIMIT 4', later: ' OFFSET 2' }

export function page(key: string) {
  return pages[key]
}

type Sink = { append(piece: SQLStatement): void }

export function paginate(target: Sink) {
  target.append(sql` OFFSET 3`)
}
