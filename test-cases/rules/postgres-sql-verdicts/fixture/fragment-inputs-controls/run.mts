import { query } from '@example/db'
import sql from 'sql-template-strings'
import { aliased, optional, branch, mutable, shadow, changed, other } from './parts.mjs'
import { unavailable } from './absent.mjs'

declare const flag: boolean
declare const dynamic: string
declare function makeFilter(): string

const copy = aliased
copy.append(dynamic)
query(sql`SELECT 1`.append(' ').append(aliased))

const maybe = sql`SELECT 2`
maybe.append?.(optional)
query(maybe)

const choice = sql`SELECT 3`
if (flag) choice.append(branch)
query(choice)

let target = sql`SELECT 4`
target = getBuilder()
target.append(mutable)
query(target)

export function hidden(sql: any) {
  const local = sql`SELECT 5`
  local.append(shadow)
  query(local)
}

const replaced = sql`SELECT 6`
replaced.append = unknown
replaced.append(changed)
query(replaced)

const original = sql`SELECT 7`
const alias = original
alias.append(other)
query(original)

query(sql`SELECT 8`.append(unavailable))
query(`SELECT 9 ${makeFilter()}`)
query(dynamic)

const indirect = sql`SELECT 10`
indirect.append(makeFilter())
query(indirect)

import { shared, nested, guarded } from './parts.mjs'
query(sql`SELECT 11`.append(' ').append(shared))

function shadowed(nested: string) {
  const builder = sql`SELECT 12`
  builder.append(nested)
  query(builder)
}
query(sql`SELECT 13`.append(nested))

const afterEffect = sql`SELECT 14`
afterEffect.append(makeFilter()).append(guarded)
query(afterEffect)

import { edited } from './parts.mjs'
query(sql`SELECT 15`.append(edited))

const known = ' '
query(sql`SELECT 16`.append(known).append(makeFilter()))

import { key, source } from './parts.mjs'

export function localPage(active: boolean) {
  if (active) {
    const local = sql`SELECT `
    local.append(key)
    local.append(sql` AS code`).append(source).append(sql` WHERE id = ${42} OFFSET 1`)
    return query(local)
  }
}

import { firstPart, nextPart } from './absent.mjs'
query(sql`SELECT 17`.append(firstPart()).append(nextPart()).append(flag ? sql` AND true` : sql``))
