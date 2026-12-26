import { query } from '@example/db'

const rows = [{ table: 'cats', col: 'cat_id' }, { table: 'dogs', col: 'dog_id' }] as const

export function lookup(name: string, column: string) {
  const row = rows.find(r => r.table === name)
  if (!row || row.col !== column) throw new Error()
  return query(`SELECT ${row.col} FROM ${row.table}`)
}

const others = [{ table: 'cats', col: 'cat_id' }, { table: 'dogs', col: 'dog_id' }] as const

export function unsafe(name: string, skip: boolean) {
  const row = others.find(r => r.table === name)
  if (!row && skip) throw new Error()
  return query(`SELECT ${row.col} FROM ${row.table}`)
}
