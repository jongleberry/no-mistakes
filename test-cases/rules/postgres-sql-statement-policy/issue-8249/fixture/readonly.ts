import type { Query } from './db'
const COLUMNS = ['a', 'b'] as const
export function readColumns(query: Query) {
  return query(`SELECT "${COLUMNS.join('", "')}" FROM items`)
}
