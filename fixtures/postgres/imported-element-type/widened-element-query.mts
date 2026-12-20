import { read } from '@example/db'
import { TABLES } from './widened-element.mjs'

export function load(table: (typeof TABLES)[number]) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
