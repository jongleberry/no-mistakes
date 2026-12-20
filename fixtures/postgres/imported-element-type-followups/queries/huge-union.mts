import { read } from '@example/db'
import type { HugeTable } from '../shared/big-union.mjs'

export function readHuge(table: HugeTable) {
  return read(`SELECT id FROM ${table} ORDER BY id DESC LIMIT 1`)
}
