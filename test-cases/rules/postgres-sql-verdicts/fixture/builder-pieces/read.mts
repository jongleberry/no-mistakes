import { query } from '@example/db'
import sql from 'sql-template-strings'
import { wrap, page, paginate } from './parts.mjs'

query(wrap(sql`WHERE id > ${1}`.append(' OFFSET 1')))
const end = page('later')
const statement = sql`SELECT id FROM books`
statement.append(end)
query(statement)
query(wrap(sql`WHERE id > ${2}`.append(sql` LIMIT ${4}`)))

const books = sql`SELECT id FROM books`
paginate(books)
query(books)

function narrow(target: ReturnType<typeof sql>, active: boolean) {
  if (active) target.append(sql` WHERE active = ${active}`)
}

export function list(active: boolean) {
  const recent = sql`SELECT id FROM books`
  narrow(recent, active)
  query(recent)
}

// Already readable without a fluent argument.
query(wrap(sql`WHERE id > ${3} OFFSET 8`))
query(wrap(sql`WHERE id > ${4}`.append(` ORDER BY id`).append(sql` LIMIT ${2}`)))
