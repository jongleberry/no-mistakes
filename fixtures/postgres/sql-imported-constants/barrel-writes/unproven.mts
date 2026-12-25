import { read } from 'db'
import { direct } from './direct.mts'
import { direct as directThrough } from './direct-barrel.mts'
import { renamed } from './renamed.mts'
import { alias } from './renamed-barrel.mts'
import { chained } from './chained.mts'
import { chained as inner } from './chain-inner.mts'
import { chained as outer } from './chain-outer.mts'
import { looped } from './looped.mts'
import { again } from './loop-a.mts'
import { kept } from './shared.mts'
import { kept as keptThrough, extra } from './shared-barrel.mts'
import { catalog } from './catalog.mts'
import { catalog as catalogThrough } from './catalog-barrel.mts'
export const directList = () =>
  read(`SELECT * FROM (${direct.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const directBarrel = () =>
  read(`SELECT * FROM (${directThrough.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const renamedList = () =>
  read(`SELECT * FROM (${renamed.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const renamedBarrel = () =>
  read(`SELECT * FROM (${alias.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const chainedList = () =>
  read(`SELECT * FROM (${chained.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const chainInner = () =>
  read(`SELECT * FROM (${inner.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const chainOuter = () =>
  read(`SELECT * FROM (${outer.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const loopedList = () =>
  read(`SELECT * FROM (${looped.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const loopBarrel = () =>
  read(`SELECT * FROM (${again.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const keptList = () =>
  read(`SELECT * FROM (${kept.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const keptBarrel = () =>
  read(`SELECT * FROM (${keptThrough.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const extraBarrel = () =>
  read(`SELECT * FROM (${extra.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export function catalogDirect(kind: keyof typeof catalog) {
  const target = catalog[kind]
  return read(`SELECT * FROM ${target.table}`, [])
}
export function catalogBarrel(kind: keyof typeof catalogThrough) {
  const target = catalogThrough[kind]
  return read(`SELECT * FROM ${target.table}`, [])
}
