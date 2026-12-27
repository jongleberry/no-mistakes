import {read} from 'db'
import {lookup} from './data.mts'

export function length(k:'r'|'b') {
  const {table} = lookup(k)
  return read(`SELECT ${table.length}`)
}

const tables = {r:'red',b:'blue'} as const
declare const Object: {hasOwn(target: unknown, key: string): boolean}
Object.hasOwn(tables, 'r')
function lock(k:'r'|'b') {return `SELECT id FROM ${tables[k]} FOR UPDATE`}
export function run(k:'r'|'b') {return read(lock(k))}
