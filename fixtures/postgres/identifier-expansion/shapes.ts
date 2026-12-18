import { query } from '@example/db'

const names = ['a_votes', 'b_votes'] as const
const rows = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const

for (const table of names) query(`SELECT 1 FROM ${table}`)
for (const row of rows) query(`SELECT ${row.column} FROM ${row.table}`)

function typed(table: 'a_votes' | 'b_votes', other: (typeof names)[number], col: (typeof rows)[number]['column']) {
  query(`SELECT 1 FROM ${table}`)
  query(`SELECT 1 FROM ${other}`)
  query(`SELECT ${col} FROM a_votes`)
  const local: 'a_votes' | 'b_votes' = other
  query(`SELECT 1 FROM ${local}`)
}

function find(name: string) {
  const match = rows.find(c => c.table === name)
  if (!match) throw new Error('unknown')
  query(`SELECT ${match.column} FROM ${match.table}`)
}

const many = ['a','b','c','d','e','f','g','h','i']
for (const table of many) {
  for (const column of many) query(`SELECT ${column} FROM ${table}`)
}

const eight = ['a','b','c','d','e','f','g','h']
const sixteen = [...eight, ...eight]
const large = [...sixteen, ...sixteen, ...sixteen, ...sixteen, 'extra']
for (const t of large) query(`SELECT 1 FROM ${t}`)
for (const t of eight) {
  for (const c of eight) query(`SELECT ${c} FROM ${t} LIMIT 1`)
}

const one: 'a_votes' | 'b_votes' = 'a_votes'
query(`SELECT 1 FROM ${one}`)
const choices = [
  { key: 'a', table: 'a_votes' },
  { key: 'a', table: 'b_votes' },
  { key: 'b', table: 'b_votes' },
]
function firstMatching() {
  const hit = choices.find(c => c.key === 'a')
  if (!hit) return
  query(`SELECT 1 FROM ${hit.table}`)
}

const stable = ['a_votes']
const additional = [...stable]
additional.push('b_votes')
for (const table of stable) query(`SELECT 1 FROM ${table}`)

const exact: readonly [{ readonly table: 'a_votes' }] = [{ table: 'a_votes' }] as const
const tuple: readonly ['b_votes'] = ['b_votes']
function exactTypes(a: (typeof exact)[number]['table'], b: (typeof tuple)[number]) {
  query(`SELECT 1 FROM ${a}`)
  query(`SELECT 1 FROM ${b}`)
}

const spreadTuple = [...exact] as const
function copied(table: (typeof spreadTuple)[number]['table']) {
  query(`SELECT 1 FROM ${table}`)
}

const labeled = [{ table: 'a_votes', label: 'Votes' as string }] as const
const copiedRows = [...labeled] as const
function projected(t: (typeof copiedRows)[number]['table'], label: (typeof copiedRows)[number]['label']) {
  query(`SELECT 1 FROM ${t}`)
  query(`SELECT 1 FROM ${label}`)
}

type Described = { table: string; label: string }
const contextual = [({ table: 'a_votes', label: 'Votes' as string } satisfies Described)] as const
const asserted = [({ table: 'a_votes', label: 'Votes' as string } as const satisfies Described)] as const
function contextualTypes(a: (typeof contextual)[number]['table'], b: (typeof asserted)[number]['table']) {
  query(`SELECT 1 FROM ${a}`)
  query(`SELECT 1 FROM ${b}`)
}
for (const row of contextual) query(`SELECT 1 FROM ${row.table}`)

const specific = [({ table: 'a_votes' as const, label: 'Votes' } satisfies Described)] as const
function fieldTypes(t: (typeof specific)[number]['table'], label: (typeof specific)[number]['label']) {
  query(`SELECT 1 FROM ${t}`)
  query(`SELECT 1 FROM ${label}`)
}

export const exportedTuple = [{ table: 'a_votes' }, { table: 'b_votes' }] as const
function byType(t: (typeof exportedTuple)[number]['table']) {
  query(`SELECT 1 FROM ${t}`)
}
function sameName(key: string) {
  const row = rows.find(row => row.table === key)
  if (!row) return
  query(`SELECT 1 FROM ${row.table}`)
}
function byRow() {
  const row: (typeof rows)[number] = rowsForType()
  query(`SELECT 1 FROM ${row.table}`)
}
declare function rowsForType(): (typeof rows)[number]
function unrelated(row: string) { return row.toUpperCase() }
const stringRows = ['a_votes', 'b_votes']
let assigned
for (assigned of stringRows) {}
for (const t of stringRows) query(`SELECT 1 FROM ${t}`)

