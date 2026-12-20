import { query } from '@example/db'
import { configure } from './config'

export const FIRST = [{ table: 'a_votes', column: 'id' }]
const PRIVATE = [{ table: 'a_votes', column: 'id' }]
const EARLY = [...FIRST.map(c => ({ table: c.table, column: c.column }))]
const NAMES = [...FIRST.map(c => c.table)]
const AGAIN = [...FIRST.map(c => ({ table: c.table, column: c.column }))]
export const ROOT = [{ table: 'a_votes', column: 'id' }]
configure()
const LOOKUP = [...ROOT.map(c => ({ table: c.table, column: c.column }))]
const LOCAL = [...PRIVATE.map(c => ({ table: c.table, column: c.column }))]
export const SECOND = [{ table: 'a_votes', column: 'id' }]
await 0
const LATE = [...SECOND.map(c => ({ table: c.table, column: c.column }))]

export async function readLookup(table: string) {
  const found = LOOKUP.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}

export async function readEarly(table: string) {
  const found = EARLY.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}

export async function readLocal(table: string) {
  const found = LOCAL.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}

export async function readLate(table: string) {
  const found = LATE.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}

export async function readAgain(table: string) {
  console.log(NAMES)
  const found = AGAIN.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}
