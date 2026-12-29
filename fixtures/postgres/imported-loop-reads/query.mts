import { query } from 'db'
import { tables } from './tables.mts'

export function list(position: number) {
  const table = tables[position]
  if (table) return query(`SELECT id FROM ${table}`)
}
