import { read } from 'db'
import { imported } from './form-lists.mts'
const names = ['cats', 'dogs'] as const
const pages = [{ table: 'cats' }, { table: 'dogs' }] as const
export async function textIndex(position: string) {
  const table = names[position as any]
  if (!table) return
  return read(`SELECT * FROM ${table}`)
}
