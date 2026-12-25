import type { TxQuery } from '@db/client'

const PARTS = [
  'SELECT id',
  'FROM rooms',
  'OFFSET 5',
] as const

const QUERY = PARTS.join('\n')

export function arrayJoinDirect(query: TxQuery) {
  return query(PARTS.join('\n'))
}

export function arrayJoinConst(query: TxQuery) {
  return query(QUERY)
}

export function arrayJoinConditional(query: TxQuery, on: boolean) {
  return query(on ? PARTS.join('\n') : 'SELECT 1')
}
