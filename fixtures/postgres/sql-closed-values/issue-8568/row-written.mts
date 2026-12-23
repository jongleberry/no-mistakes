import { read } from 'db'
import { CAT, DOG } from './row-written-records.mts'
const targets = [CAT, DOG] as const
export async function lookup(name: string) {
  const target = targets.find(value => value.table === name)
  if (!target) throw Error()
  target.table = more()
  return read(`SELECT '${target.type}' FROM ${target.table}`)
}
