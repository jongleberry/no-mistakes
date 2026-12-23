import { read } from 'db'
import { CATS, DOGS } from './string-barrel.mts'
const tables = [CATS, DOGS] as const
export async function run(name: string) {
  const table = tables.find(table => table === name)
  if (!table) throw new Error()
  return read(`SELECT id FROM ${table}`)
}
