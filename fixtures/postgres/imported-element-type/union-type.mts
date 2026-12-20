import { read } from '@example/db'
import { type Union } from './names.mjs'

export function load(table: Union) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
