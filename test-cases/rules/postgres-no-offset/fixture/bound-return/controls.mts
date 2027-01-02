import { query } from '@example/db'
import sql from 'sql-template-strings'
import { page } from './factory.mjs'
import { missing } from './missing.mjs'

declare function external(value: Date): unknown

function shadowed(sql: any) {
  const data = external(new Date())
  return sql`SELECT ${data} OFFSET 6`
}

function changed(value: Date) {
  return sql`SELECT ${value} OFFSET 7`
}
changed = external

function maybe(value: Date) {
  if (value) return external(value)
  return sql`SELECT 1 OFFSET 8`
}

function mutate(value: Date) {
  const statement = sql`SELECT 1`
  const alias = statement
  alias.append(external(value))
  return statement
}

export function run(value: number, tag: any, flag: boolean) {
  const alias = page
  query(alias(new Date(value * 2)))
  query(page?.(new Date(value * 2)))
  query(missing(new Date(value * 2)))
  query(changed(new Date(value * 2)))
  query((flag ? page : external)(new Date(value * 2)))
  query(shadowed(tag))
  query(maybe(new Date(value * 2)))
  query(mutate(new Date(value * 2)))
  query('SELECT id FROM books OFFSET 9')
}

export function hidden(page: typeof external, value: number) {
  query(page(new Date(value * 2)))
}

export function open(statement: string) {
  query(statement)
}
