import { read } from '@example/db'
import type { Open } from './names.mjs'

export function load(table: Open) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
