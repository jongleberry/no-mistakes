import { read } from 'db'
import { CAT, DOG } from './row-passed-records.mts'
const targets = [CAT, DOG] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  return register(target) && read(`SELECT '${target.type}' FROM ${target.table}`)
}
