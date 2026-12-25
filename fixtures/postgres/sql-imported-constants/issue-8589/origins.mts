import { write } from '@data-stores/psql'
import { aliased, renamed as pets, reassigned, widened, spread } from './catalogs.mts'
import { mutated } from './mutated.mts'
import { writtenElsewhere } from './writtenelsewhere.mts'
import { uneven } from './uneven.mts'
import { escaped } from './escaped.mts'
import { forwarded } from './barrel.mts'
import { missing } from './missing.mts'
declare function observe(row: unknown): void
export function aliasedImport(kind: keyof typeof pets) {
  const target = pets[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function oneReExport(kind: keyof typeof forwarded) {
  const target = forwarded[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function nonLiteralUnproven(kind: keyof typeof aliased) {
  const target = aliased[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function letUnproven(kind: keyof typeof reassigned) {
  const target = reassigned[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function mutatedUnproven(kind: keyof typeof mutated) {
  const target = mutated[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function widenedUnproven(kind: keyof typeof widened) {
  const target = widened[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function spreadUnproven(kind: keyof typeof spread) {
  const target = spread[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function writtenElsewhereUnproven(kind: keyof typeof writtenElsewhere) {
  const target = writtenElsewhere[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function unevenUnproven(kind: keyof typeof uneven) {
  const target = uneven[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function missingUnproven(kind: keyof typeof missing) {
  const target = missing[kind]
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
export function escapedUnproven(kind: keyof typeof escaped) {
  const target = escaped[kind]
  observe(target)
  return write(`DELETE FROM ${target.table} WHERE ${target.column} = $1`, [1])
}
