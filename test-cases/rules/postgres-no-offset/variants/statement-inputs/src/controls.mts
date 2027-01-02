import { read } from '@example/db'
import sql from 'sql-template-strings'
import { shared, choose, number, page, before } from './parts.mjs'
import { missing } from './missing.mjs'

export function uncertain(page: string, input: any, flag: boolean) {
  read(page)
  read(missing)
  read(choose?.(input))
  read(shared)
  read(number)
  let candidate = choose
  if (flag) candidate = input
  read(candidate(input))
  read(flag ? choose(input) : missing)
}

function altered(rows: { key: number }[], flag: boolean) {
  const q = sql`SELECT id FROM books`
  const alias = q
  if (flag) q.append(sql` WHERE id = ANY(${rows.map(row => alias.append(String(row.key)))})`)
  return q
}

export function run(rows: { key: number }[], flag: boolean) {
  read(altered(rows, flag))
}

function shadow(sql: any, rows: { key: number }[]) {
  return sql`SELECT id FROM books WHERE id = ANY(${rows.map(row => row.key)})`
}

export function opaque(tag: any, rows: { key: number }[]) {
  read(shadow(tag, rows))
}

export function shadowedDate(Date: any) {
  read(before(new Date(0)))
}
