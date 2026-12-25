import type { TxQuery } from '@db/client'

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

const CLAUSES = {
  select: 'SELECT id',
  from: 'FROM rooms',
  offset: 'OFFSET 5',
} as const

const QUIET_CLAUSES = {
  select: 'SELECT id',
  from: 'FROM rooms',
  order: 'ORDER BY id',
} as const

const QUERY = PARTS.join('\n')
const QUIET_QUERY = QUIET_PARTS.join('\n')

export function arrayJoinDirect(query: TxQuery) {
  return query(PARTS.join('\n'))
}

export function arrayJoinDirectQuiet(query: TxQuery) {
  return query(QUIET_PARTS.join('\n'))
}

export function arrayJoinConst(query: TxQuery) {
  return query(QUERY)
}

export function arrayJoinConstQuiet(query: TxQuery) {
  return query(QUIET_QUERY)
}

export function arrayJoinMapped(query: TxQuery) {
  return query(PARTS.map(part => part).join('\n'))
}

export function arrayJoinMappedQuiet(query: TxQuery) {
  return query(QUIET_PARTS.map(part => part).join('\n'))
}

export function arrayJoinValues(query: TxQuery) {
  return query(Object.values(CLAUSES).join('\n'))
}

export function arrayJoinValuesQuiet(query: TxQuery) {
  return query(Object.values(QUIET_CLAUSES).join('\n'))
}

export function arrayJoinConditional(query: TxQuery, on: boolean) {
  return query(on ? PARTS.join('\n') : 'SELECT 1')
}

export function arrayJoinConditionalQuiet(query: TxQuery, on: boolean) {
  return query(on ? QUIET_PARTS.join('\n') : 'SELECT 1')
}
