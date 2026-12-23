import { read } from 'db'
import { CAT } from './mixed-records.mts'
const targets = [CAT, { table: 'dogs', type: 'dog' }] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  return read(`SELECT '${target.type}' FROM ${target.table}`)
}
