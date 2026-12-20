import { read } from '@example/db'
import type { Kind } from './kinds.mts'

export function paired(kind: Kind) {
  return read(`SELECT ${kind}_id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
}

export function shadowed<Kind extends string>(kind: Kind) {
  return read(`SELECT id FROM ${kind}_records LIMIT 1`)
}
