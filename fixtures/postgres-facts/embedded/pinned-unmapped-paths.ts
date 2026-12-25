import { query } from '@example/db'
import sql from 'sql-template-strings'

const PARTS = [
  'SELECT id',
  'FROM rooms',
  'OFFSET 5',
] as const

const QUIET_PARTS = [
  'SELECT id',
  'FROM rooms',
  'ORDER BY id',
] as const

const TAIL = `
ORDER BY id
OFFSET 5`

const QUIET_TAIL = `
ORDER BY id`

export function objectJoin() {
  return query({ text: PARTS.join('\n') })
}

export function objectJoinQuiet() {
  return query({ text: QUIET_PARTS.join('\n') })
}

export function objectTemplate() {
  return query({ text: `SELECT id\n${TAIL}` })
}

export function objectTemplateQuiet() {
  return query({ text: `SELECT id\n${QUIET_TAIL}` })
}

export function dynamicAppendPrefix(extra: unknown) {
  return query(sql`SELECT id\nFROM rooms\nOFFSET 5`.append(extra))
}

export function dynamicAppendPrefixQuiet(extra: unknown) {
  return query(sql`SELECT id\nFROM rooms\nORDER BY id`.append(extra))
}
