import { read } from '@example/db'
import type { Kind } from './kinds.mts'

export function newest(kind: Kind) {
  return read(`SELECT id FROM ${kind}_records ORDER BY id DESC LIMIT 1`)
}
