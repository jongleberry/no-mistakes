import { names } from './escaped-import-list.mts'
import { read } from 'db'
export async function fromImport(position: number) {
  const table = names[position]
  if (!table) return
  table.call(names)
  return read(`SELECT * FROM ${table}`)
}
