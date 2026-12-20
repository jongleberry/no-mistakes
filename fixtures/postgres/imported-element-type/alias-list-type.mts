import { read } from '@example/db'
import type { LIST } from './names.mjs'

export function load(table: (typeof LIST)[number]) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
