import { read } from 'db'
import { imported } from './form-lists.mts'
const names = ['cats', 'dogs'] as const
const pages = [{ table: 'cats' }, { table: 'dogs' }] as const
export async function optionalIndex(position?: number) {
  const table = names[position!]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
