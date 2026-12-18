import { query } from '@example/db'
import { missing } from './missing'

const names = ['a_votes']
names.push('b_votes')
for (const t of names) query(`SELECT 1 FROM ${t}`)
let mutable = ['a_votes']
for (const t of mutable) query(`SELECT 1 FROM ${t}`)
for (const t of missing) query(`SELECT 1 FROM ${t}`)
const tables = { a: 'a_votes', b: 'b_votes' } as const
function open(name: string) {
  query(`SELECT 1 FROM ${tables[name]}`)
  query(`SELECT 1 FROM ${name}`)
}
const computed = [String('a_votes')]
for (const t of computed) query(`SELECT 1 FROM ${t}`)
const rows = [{ table: 'a_votes' }]
const row = rows.find(c => c.table === 'a_votes')
query(`SELECT 1 FROM ${row.table}`)

const changed = [{ table: 'a_votes' }]
function updated(name: string) {
  const item = changed.find(c => c.table === name)
  if (!item) return
  item.table = name
  query(`SELECT 1 FROM ${item.table}`)
}
const escaped = [{ table: 'b_votes' }]
for (const item of escaped) {
  item.table = 'other'
  query(`SELECT 1 FROM ${item.table}`)
}

const wide: string[] = ['a_votes']
const inferred = ['a_votes']
function wideTypes(a: (typeof wide)[number], b: (typeof inferred)[number]) {
  query(`SELECT 1 FROM ${a}`)
  query(`SELECT 1 FROM ${b}`)
}
const original = [{ table: 'a_votes' }]
const copy = [...original]
copy[0].table = 'b_votes'
for (const item of original) query(`SELECT 1 FROM ${item.table}`)

const lookup = [{ table: 'a_votes' }]
const found = lookup.find(c => c.table === 'a_votes')
if (found) found.table = 'b_votes'
for (const item of lookup) query(`SELECT 1 FROM ${item.table}`)

const wideRow: readonly [{ readonly table: string }] = [{ table: 'a_votes' }] as const
function widenedField(a: (typeof wideRow)[number]['table']) {
  query(`SELECT 1 FROM ${a}`)
}

const exact: readonly ['a_votes'] = ['a_votes']
const spread = [...(exact as readonly ('a_votes' | 'b_votes')[])] as const
const strings = ['a_votes' as string] as const
const objects = [{ table: 'a_votes' as string }] as const
function asserted(t: (typeof spread)[number], s: (typeof strings)[number], key: (typeof objects)[number]['table']) {
  query(`SELECT 1 FROM ${t} ${t === 'a_votes' ? 'LIMIT 1' : ''}`)
  query(`SELECT 1 FROM ${s}`)
  query(`SELECT 1 FROM ${key}`)
}
for (const t of spread) query(`SELECT 1 FROM ${t}`)

export const publicRows = [{ table: 'a_votes' }]
const sharedRows = [...publicRows]
function deferredRead() {
  for (const r of publicRows) query(`SELECT 1 FROM ${r.table}`)
  for (const r of sharedRows) query(`SELECT 1 FROM ${r.table}`)
}

const rowTypes = [{ table: 'a_votes' }] as const
declare function makeRow(): (typeof rowTypes)[number]
const typedRow: (typeof rowTypes)[number] = makeRow()
const escapedRow: any = typedRow
escapedRow.table = 'b_votes'
query(`SELECT 1 FROM ${typedRow.table}`)

const assignedRows = [{ table: 'a_votes' }]
let item
for (item of assignedRows) item.table = 'b_votes'
for (const r of assignedRows) query(`SELECT 1 FROM ${r.table}`)

const delayedRows = [{ table: 'a_votes' }]
function delayedWrite(key: string) {
  function change() { delayedHit!.table = 'b_votes' }
  const delayedHit = delayedRows.find(c => c.table === key)
  if (!delayedHit) return
  change()
  query(`SELECT 1 FROM ${delayedHit.table}`)
}

export const publicRow: (typeof rowTypes)[number] = makeRow()
function readPublic() { query(`SELECT 1 FROM ${publicRow.table}`) }
declare function replaceTable(row: { table: string }): void
for (const loopRow: (typeof rowTypes)[number] = makeRow(); ; ) {
  replaceTable(loopRow)
  query(`SELECT 1 FROM ${loopRow.table}`)
  break
}
