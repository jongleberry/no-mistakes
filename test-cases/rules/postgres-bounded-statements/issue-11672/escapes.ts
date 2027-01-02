import type { Query } from '@example/db'
import sql from 'sql-template-strings'

declare function expose(value: unknown): void
declare function replace(): Query

export function write(r: { query: Query; k: string }) {
  const { k } = r
  r.query = replace()
  return r.query(sql`SELECT ${k}`)
}

export function pass(r: { query: Query; k: string }) {
  const alias = r
  const { k } = r
  expose(alias)
  return r.query(sql`SELECT ${k}`)
}

export function spread(r: { query: Query; k: string }) {
  const { k, ...rest } = r
  expose(rest)
  return r.query(sql`SELECT ${k}`)
}

export function nested(r: { query: Query; options: { k: string } }) {
  const { options: { k } } = r
  return r.query(sql`SELECT ${k}`)
}

export function fallback(r: { query: Query; k?: string }) {
  const { k = expose(r) } = r
  return r.query(sql`SELECT ${k}`)
}

export function detached(r: { query: Query; k: string }) {
  const { query: run, k } = r
  expose(run)
  run(sql`SELECT id FROM books`)
  return r.query(sql`SELECT ${k}`)
}

export function choose(r: { query: Query; k: string }, other: typeof r, flag: boolean) {
  const { k } = flag ? r : other
  return r.query(sql`SELECT ${k}`)
}

export function computed(r: { query: Query; k: string }, key: 'k') {
  const { [key]: value } = r
  return r.query(sql`SELECT ${value}`)
}

export function optional(r: { query: Query; k: string }, other?: { value: typeof r }) {
  const { k } = other?.value ?? r
  return r.query(sql`SELECT ${k}`)
}
