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
