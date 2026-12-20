import { read } from '@example/db'
import type { DECLARED } from './names.mjs'

export function load(table: (typeof DECLARED)[number]) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
