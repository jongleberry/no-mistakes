import { read } from '@example/db'
import type { Name } from './widened-element.mjs'

export function load(table: Name) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
