import { read } from 'db'
import { imported } from './form-lists.mts'
const names = ['cats', 'dogs'] as const
const pages = [{ table: 'cats' }, { table: 'dogs' }] as const
export async function computed(position: number) {
  const table = names[position + 1]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
