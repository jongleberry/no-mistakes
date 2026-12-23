import { read } from 'db'
import { WRITTEN } from './unrelated-config.mts'
const targets = [
  { table: 'cats', schema: WRITTEN.schema },
  { table: 'dogs', schema: WRITTEN.schema },
] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  return read(`SELECT id FROM ${target.schema} WHERE id = $1`, [1])
}
