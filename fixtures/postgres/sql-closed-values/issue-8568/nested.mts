import { read } from 'db'
import { CATALOG } from './nested-records.mts'
const lists = [CATALOG]
export async function lookup(name: string) {
  const found = lists.find(value => value === name)
  if (!found) return
  found.cats.table = name
  return read(`SELECT 1 FROM ${found.cats}`)
}
