import { read } from '@example/db'
import type { BigTable } from '../shared/big-union.mjs'

export function readBig(table: BigTable) {
  return read(`SELECT id FROM ${table} ORDER BY id DESC LIMIT 1`)
}
