import { write } from '@data-stores/psql'
import { catalog } from './keys-catalog.mts'
const other = { eel: {} } as const
export function openKeyUnproven(kind: string) {
  const target = catalog[kind as keyof typeof catalog]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function optionalKeyUnproven(kind?: keyof typeof catalog) {
  const target = catalog[kind!]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function reassignedKeyUnproven(kind: keyof typeof catalog, next: string) {
  kind = next as keyof typeof catalog
  const target = catalog[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function otherKeyUnproven(kind: keyof typeof other) {
  const target = catalog[kind as never]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function letRowUnproven(kind: keyof typeof catalog) {
  let target = catalog[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function keyInTextUnproven(kind: keyof typeof catalog) {
  return write(`DELETE FROM ${kind} WHERE id = $1`, [1])
}
