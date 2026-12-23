import { read } from 'db'
import { PLAIN } from './plain-config.mts'
const targets = [
  { table: 'cats', schema: PLAIN.schema },
  { table: 'dogs', schema: PLAIN.schema },
] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  return read(`SELECT id FROM ${target.table} WHERE id = $1`, [1])
}
