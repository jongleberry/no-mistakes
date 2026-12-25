import { read } from 'db'
import { CATS } from './string-names.mts'
const tables = [CATS, 'dogs'] as const
export async function run(name: string) {
  const table = tables.find(table => table === name)
  if (!table) throw new Error()
  return read(`SELECT id FROM ${table}`)
}
