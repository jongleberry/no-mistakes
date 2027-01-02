import sql from 'sql-template-strings'

export const columns = sql`id`
export const source = sql` FROM books`
export const page = sql` OFFSET 3`

export function preview() {
  return sql`SELECT `.append(columns)
}
