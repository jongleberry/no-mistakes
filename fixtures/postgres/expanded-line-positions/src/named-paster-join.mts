import type { TxQuery } from '@db/client'

const COLUMNS = ['name', 'owner'] as const
const formatColumn = (column: string) => `${column} IS NULL`

export function namedPasterJoin(query: TxQuery, skip?: 'name' | 'owner') {
  const kept = COLUMNS.filter(column => column !== skip)
  return query(
    `SELECT id FROM rooms WHERE ${kept.map(formatColumn).join('\nOR id IN (SELECT id FROM rooms OFFSET 5)\nOR ')}`,
  )
}

export function namedPasterJoinQuiet(query: TxQuery, skip?: 'name' | 'owner') {
  const kept = COLUMNS.filter(column => column !== skip)
  return query(
    `SELECT id FROM rooms WHERE ${kept.map(formatColumn).join('\nOR ')}`,
  )
}
