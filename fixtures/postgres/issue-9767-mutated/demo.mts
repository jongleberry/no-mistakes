import {read} from 'db'
import {first} from './data.mts'
const configs=[first]
export function find(name:string) {
  const c=configs.find(c=>c.label===name)
  if (!c) throw Error()
  return read(`SELECT id FROM ${c.table}`)
}
