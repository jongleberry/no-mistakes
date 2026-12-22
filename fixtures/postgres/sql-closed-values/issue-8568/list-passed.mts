import { read } from 'db'
import { CAT, DOG } from './list-passed-records.mts'
const targets = [CAT, DOG] as const
register(targets)
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  return read(`SELECT '${target.type}' FROM ${target.table}`)
}
