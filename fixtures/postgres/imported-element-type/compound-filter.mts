import { read } from '@example/db'
import { TABLES } from './tables.mjs'
import { OTHER } from './other.mjs'

const kept = TABLES.filter(x => x !== 'alpha_rows' && x !== 'beta_rows')
const selected = TABLES.filter(x => x === 'alpha_rows' || x === 'beta_rows')
const nested = TABLES.filter(x => !(x === 'alpha_rows' || x === 'beta_rows') && x !== 'skipped_rows')

export function conjunction(table: (typeof kept)[number]) {
  return read(`SELECT id FROM ${table} OFFSET 1`)
}

export function disjunction(table: (typeof selected)[number]) {
  return read(`SELECT id FROM ${table} OFFSET 1`)
}

export function negation(table: (typeof nested)[number]) {
  return read(`SELECT id FROM ${table} OFFSET 1`)
}

declare function permitted(value: string): boolean
const unknown = OTHER.filter(x => x !== 'alpha_rows' && permitted(x))

export function opaque(table: (typeof unknown)[number]) {
  return read(`SELECT id FROM ${table} LIMIT 1`)
}
