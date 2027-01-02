import { query } from '@example/db'
import sql from 'sql-template-strings'
import { page as build, filtered } from './factory.mjs'

declare function prepare(value: number): { id: number }[]

function collect(value: number) {
  const rows = prepare(value)
  return sql`SELECT id FROM books WHERE id = ANY(${rows.map(row => row.id)})
    OFFSET 1`
}

export function run(value: number) {
  query(collect(value))
  query(build(new Date(value * 1000)))
  query(filtered({ id: value + 1 }))
}
