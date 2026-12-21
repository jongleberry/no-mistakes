import type { Query } from './db'
let COLUMNS = ['a', 'b']
export function readColumns(query: Query) {
  return query(`SELECT "${COLUMNS.join('", "')}" FROM items`)
}
