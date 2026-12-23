import { read } from 'db'
import { CATS, DOGS } from './string-names.mts'
const tables = [CATS, DOGS] as const
export async function run(position: number) {
  const table = tables[position]
  if (!table) throw new Error()
  return read(`SELECT id FROM ${table}`)
}
