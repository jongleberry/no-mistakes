import type { Query } from './db'
const COLUMNS = ['a', 'b']
COLUMNS.push('c')
export function readColumns(query: Query) {
  return query(`SELECT "${COLUMNS.join('", "')}" FROM items`)
}
