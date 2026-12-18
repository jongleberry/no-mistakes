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
