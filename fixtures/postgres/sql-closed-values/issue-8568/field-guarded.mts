import { read } from 'db'
import { cfg } from 'some-package'
const targets = [
  { table: 'cats', schema: cfg.schema },
  { table: 'dogs', schema: cfg.schema },
] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  if (target.schema !== 'public') throw Error()
  return read(`SELECT id FROM ${target.table} WHERE id = $1`, [1])
}
