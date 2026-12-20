import { query } from '@example/db'

export const tables = [{ table: 'a_votes' }, { table: 'a_votes' }] as const
export function viaPath(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}
export function viaBarrel(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}
export function viaWorkspace(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}
export function clean(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}
