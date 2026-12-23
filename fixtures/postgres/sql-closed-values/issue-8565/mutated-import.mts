import { read } from 'db'
import { names } from './mutated-import-list.mts'
export async function fromImport(position: number) {
  const table = names[position]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
