import type { Query } from './db'
const COLUMNS = ['a', 'b']
export function readColumns(query: Query, separator: string) {
  return query(`SELECT "${COLUMNS.join(separator)}" FROM items`)
}
