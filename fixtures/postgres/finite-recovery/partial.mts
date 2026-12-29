import { read } from 'db'
const palette = [
  { table: 'red', filter: ' AND active' },
  { table: 'blue', filter: '' },
] as const
export function paint(key: string, active: boolean) {
  const row = palette.find(entry => entry.table === key)
  if (!row || Boolean(row.filter) !== active) { if (active) throw Error() }
  return read(`SELECT id FROM ${row.table} WHERE id = $1${row.filter}`, [1])
}
