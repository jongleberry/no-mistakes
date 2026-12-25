import type { TxQuery } from '@db/client'

const HEAD = 'SELECT id\n'
const HEAD_LINES = `SELECT id
FROM rooms
`
const PARTS = [
  'FROM rooms',
  'OFFSET 5',
] as const
const QUIET_PARTS = [
  'FROM rooms',
  'ORDER BY id',
] as const
const TAIL = `
ORDER BY id
OFFSET 5`
const QUIET_TAIL = `
ORDER BY id`
const RECORD = {
  tail: '\nORDER BY id\nOFFSET 5',
  quiet: '\nORDER BY id',
} as const

const COMBINED = HEAD_LINES + 'OFFSET 5'
const QUIET_COMBINED = HEAD_LINES + 'ORDER BY id'
const JOINED = HEAD + PARTS.join('\n')
const QUIET_JOINED = HEAD + QUIET_PARTS.join('\n')

export function literalPlusJoin(query: TxQuery) {
  return query('SELECT id\n' + PARTS.join('\n'))
}

export function literalPlusJoinQuiet(query: TxQuery) {
  return query('SELECT id\n' + QUIET_PARTS.join('\n'))
}

export function bindingPlusJoin(query: TxQuery) {
  return query(HEAD + PARTS.join('\n'))
}

export function bindingPlusJoinQuiet(query: TxQuery) {
  return query(HEAD + QUIET_PARTS.join('\n'))
}

export function constJoined(query: TxQuery) {
  return query(JOINED)
}

export function constJoinedQuiet(query: TxQuery) {
  return query(QUIET_JOINED)
}

export function templatePlusHole(query: TxQuery) {
  return query(`SELECT id\n` + `${TAIL}`)
}

export function templatePlusHoleQuiet(query: TxQuery) {
  return query(`SELECT id\n` + `${QUIET_TAIL}`)
}

export function literalPlusMember(query: TxQuery) {
  return query('SELECT id\n' + RECORD.tail)
}

export function literalPlusMemberQuiet(query: TxQuery) {
  return query('SELECT id\n' + RECORD.quiet)
}

export function constCombined(query: TxQuery) {
  return query(COMBINED)
}

export function constCombinedQuiet(query: TxQuery) {
  return query(QUIET_COMBINED)
}
