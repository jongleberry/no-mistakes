import { query } from '@example/db'
import sql from 'sql-template-strings'
import { wrap, page } from './parts.mjs'
import { missing } from './missing.mjs'

export function run(key: string, flag: boolean) {
  const start = sql`WHERE id > 0`
  const alias = start
  query(wrap(alias.append(' OFFSET 1')))
  query(wrap(sql`WHERE id > 0`.append(key)))
  query(wrap(sql`WHERE id > 0`.append(flag ? ' LIMIT 2' : key)))
  query(wrap(sql`WHERE id > 0`.append?.(' OFFSET 1')))
  query(wrap?.(sql`WHERE id > 0`.append(' OFFSET 1')))
  query(missing(sql`WHERE id > 0`.append(' OFFSET 1')))
  query(sql`SELECT id FROM books`.append(page(key)))
  query(sql`SELECT id FROM books`.append(page('missing')))
  let part = sql`WHERE id > 0`
  part = missing()
  query(wrap(part.append(' OFFSET 1')))
}

export function shadow(sql: any) {
  query(wrap(sql`WHERE id > 0`.append(' OFFSET 1')))
}

export function hidden(wrap: any) {
  query(wrap(sql`WHERE id > 0`.append(' OFFSET 1')))
}

function optional(target: ReturnType<typeof sql>) {
  target.append?.(sql` OFFSET 4`)
}

function replaced(target: ReturnType<typeof sql>) {
  target = missing()
  target.append(sql` OFFSET 5`)
}

function escaped(target: ReturnType<typeof sql>) {
  const copy = target
  missing(copy)
  target.append(sql` OFFSET 6`)
}

const a = sql`SELECT id FROM books`
optional(a)
query(a)
const b = sql`SELECT id FROM books`
replaced(b)
query(b)
const c = sql`SELECT id FROM books`
escaped(c)
query(c)

const pages = { first: ' LIMIT 1' }
const copy = pages
copy.first = ' OFFSET 7'
function mutated(key: string) {
  return pages[key]
}
query(sql`SELECT id FROM books`.append(mutated('first')))

function guarded(target: ReturnType<typeof sql>, flag: boolean) {
  if (flag) target.append(sql` OFFSET 9`)
  else missing(target)
}

export function branch(flag: boolean) {
  const d = sql`SELECT id FROM books`
  guarded(d, flag)
  query(d)
}

const choices = { first: ' OFFSET 11' }
function shadowRecord(choices: string) {
  return choices[choices]
}
query(sql`SELECT id FROM books`.append(shadowRecord('first')))

function defaultKey(key = 'first') {
  return choices[key]
}
query(sql`SELECT id FROM books`.append(defaultKey()))

export function shadowTag(sql: any) {
  query(wrap(sql`WHERE id > 0`.append(sql` OFFSET 10`)))
}

export function changeKey() {
  let key = 'later'
  key = missing()
  const end = page(key)
  query(sql`SELECT id FROM books`.append(end))
}

function untyped(target: any) {
  target.append(sql` OFFSET 12`)
}

const e = sql`SELECT id FROM books`
untyped(e)
query(e)

function addPage(target: ReturnType<typeof sql>, cursor: number) {
  if (cursor) target.append(sql` OFFSET 13`)
}

const f = sql`SELECT id FROM books`
addPage(f, 0)
query(f)
