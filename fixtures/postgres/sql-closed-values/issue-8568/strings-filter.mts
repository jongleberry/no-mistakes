import { read } from 'db'
import { CATS, DOGS } from './string-names.mts'
const tables = [CATS, DOGS] as const
export async function run(name: string) {
  for (const table of tables.filter(table => table !== name)) {
    await read(`SELECT id FROM ${table}`)
  }
}
