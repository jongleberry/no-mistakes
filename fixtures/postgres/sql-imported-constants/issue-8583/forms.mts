import { read } from 'db'
import { names } from './form-names.mts'
declare const suffix: string
declare const separator: string
export const otherHoleUnproven = () => read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t}_${suffix}`).join(' UNION ALL ')}) u`, [])
export const computedHoleUnproven = () => read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t.toUpperCase()}`).join(' UNION ALL ')}) u`, [])
export const stringBodyUnproven = () => read(`SELECT * FROM (${names.map((t) => 'SELECT id FROM ' + t).join(' UNION ALL ')}) u`, [])
export const blockBodyUnproven = () => read(`SELECT * FROM (${names.map((t) => { return `SELECT id FROM ${t}` }).join(' UNION ALL ')}) u`, [])
export const indexUnproven = () => read(`SELECT * FROM (${names.map((t, i) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const openSeparatorUnproven = () => read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t}`).join(separator)}) u`, [])
export const filteredUnproven = () => read(`SELECT * FROM (${names.filter((t) => t !== 'a').map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export function shadowedUnproven(names: string[]) {
  return read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
}
