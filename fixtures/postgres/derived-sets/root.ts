import { query } from '@example/db'
import { changeThird, configure } from './config'

export const FIRST = [{ table: 'a_votes', column: 'id' }]
const PRIVATE = [{ table: 'a_votes', column: 'id' }]
const EARLY = [...FIRST.map(c => ({ table: c.table, column: c.column }))]
const NAMES = [...FIRST.map(c => c.table)]
const AGAIN = [...FIRST.map(c => ({ table: c.table, column: c.column }))]
const FLAGS = [{ enabled: false }]
FLAGS[0].enabled = true
export const ROOT = [{ table: 'a_votes', column: 'id' }]
const ESCAPED = [...FLAGS.map(f => f.enabled ? configure() : 'a_votes')]
const MUTATED = [...ROOT.map(c => ({ table: c.table, column: c.column }))]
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

export async function readMutated(table: string) {
  console.log(ESCAPED)
  const found = MUTATED.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}

export const THIRD = [{ table: 'a_votes', column: 'id' }]
const STALE = [...ROOT.map(c => c.column === 'id' ? c.table : changeThird())]
const COPIED = [...THIRD.map(c => ({ table: c.table, column: c.column }))]

export async function readCopied(table: string) {
  console.log(STALE)
  const found = COPIED.find(c => c.table === table)
  if (!found) return
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1])
}
